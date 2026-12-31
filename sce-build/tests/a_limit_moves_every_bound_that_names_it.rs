// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// `sce:limit` (docs/SCE_ACCEPTED_SUBSET.md §2.15): the bound a deployment may move.
//
// A `sce-static` list and the algorithm that returns it are held to one bound: a
// list may not be smaller than what the algorithm may return, because a machine holds
// the same list wherever it runs. A build that wants a larger one (a team calendar on a
// server, where a room on a microcontroller holds a few) cannot edit the number in one
// file and leave the other behind. A name in the bound of the type, `[name=N]`
// (docs/adr/0086; the legacy `sce:limit="name"` beside a `capacity` or a
// `returns-max-size` is its synonym), is what ties them, and `sce-codegen --limit name=N` is the
// number a build gives it; a document built without one is the document as written.
//
// What is asked here is that one name moves the machine's list and the algorithm's
// buffer and result together, so that what was refused when only one moved is built when
// both do; that a bound that is NOT named does not move, and the build says so the way it
// always has (the algorithm holds more than the list); that the numbers a build was given
// are in the `source-hash` of what it wrote, so that a tree built larger is not taken for
// the tree built as written; that what is not a limit is refused with its reason; and,
// of the repository's own documents, that every bound that shares a name writes the same
// number, which is what makes the name one bound.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::limit_term;
use sce_build::forge::value_type::{Bound, WrittenType};
use sce_build::generator::Language;
use sce_build::{compile_forge_file, ForgeCompileOptions};
use tempfile::{tempdir, TempDir};

fn sce_codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The algorithm: `count` copies of `value`, the most `bound` of them. `limit` is what
/// its `capacity` and `returns-max-size` carry, `" sce:limit=\"room\""` or nothing.
fn algorithm(bound: u32, limit: &str) -> String {
    format!(
        r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="copies" version="1.0">
  <sce:signature>
    <sce:param name="value" type="uint8"/>
    <sce:param name="count" type="uint8"/>
    <sce:return type="list&lt;uint8&gt;" returns-max-size="{bound}"{limit} may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="list&lt;uint8&gt;" capacity="{bound}"{limit}/>
    <sce:var name="i" type="uint8" init="0"/>
    <sce:while cond="i &lt; count" max-iter="8">
      <sce:append target="out" expr="value"/>
      <sce:assign target="i" expr="i + 1"/>
    </sce:while>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"##
    )
}

/// The statechart that assigns the algorithm's list to `shown`, whose own bound is
/// `bound` and carries `limit`.
fn machine(bound: u32, limit: &str) -> String {
    format!(
        r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static">
  <sce:import kind="algorithm" src="copies.scxml" as="Copies"/>
  <datamodel>
    <data id="shown" sce:type="list&lt;uint8&gt;" sce:capacity="{bound}"{limit}/>
    <data id="n" sce:type="uint8" expr="3"/>
  </datamodel>
  <state id="s">
    <transition event="go" type="internal">
      <assign location="shown" expr="Copies(n, 2)"/>
    </transition>
  </state>
</scxml>
"##
    )
}

const ROOM: &str = " sce:limit=\"room\"";

/// The two documents in a directory of their own.
fn documents(algorithm_text: &str, machine_text: &str) -> (TempDir, PathBuf) {
    let dir = tempdir().expect("tempdir");
    std::fs::write(dir.path().join("copies.scxml"), algorithm_text).expect("write algorithm");
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, machine_text).expect("write probe");
    (dir, path)
}

fn codegen(args: &[&str], path: &Path) -> (bool, String) {
    let out = Command::new(sce_codegen_bin())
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

/// `check` of the statechart under the limits `given`.
fn check(machine_text: &str, algorithm_text: &str, given: &[&str]) -> (bool, String) {
    let (_dir, path) = documents(algorithm_text, machine_text);
    let mut args: Vec<&str> = Vec::new();
    for limit in given {
        args.push("--limit");
        args.push(limit);
    }
    args.extend(["check", "-l", "rust"]);
    codegen(&args, &path)
}

#[test]
fn a_document_without_a_deployment_is_built_as_written() {
    // The list holds eight, the algorithm four: it is taken, as it is without a name.
    let (ok, out) = check(&machine(8, ROOM), &algorithm(4, ROOM), &[]);
    assert!(
        ok,
        "a list that can hold what the algorithm returns:\n{out}"
    );
    // And a list of three cannot, named or not.
    let (ok, out) = check(&machine(3, ROOM), &algorithm(4, ROOM), &[]);
    assert!(!ok, "expected a refusal, got:\n{out}");
    assert!(out.contains("at most 4"), "the refusal must say 4:\n{out}");
}

#[test]
fn one_name_moves_the_list_and_the_algorithm_together() {
    // Written, the list holds three and the algorithm may return four: refused, as above.
    // Both under `room=2` hold two, and a list that holds all the algorithm may return
    // is taken: the name moved the two together, which editing one file could not.
    let (ok, out) = check(&machine(3, ROOM), &algorithm(4, ROOM), &["room=2"]);
    assert!(ok, "both moved to two:\n{out}");
    let (ok, out) = check(&machine(3, ROOM), &algorithm(4, ROOM), &["room=4096"]);
    assert!(ok, "both moved to 4096:\n{out}");
}

#[test]
fn a_bound_that_is_not_named_does_not_move() {
    // The algorithm names its bound and the list does not: `room=9` moves the algorithm to
    // nine, the list stays at four, and the list can no longer hold what the algorithm
    // may return. The build says so as it always has.
    let (ok, out) = check(&machine(4, ""), &algorithm(4, ROOM), &["room=9"]);
    assert!(!ok, "expected a refusal, got:\n{out}");
    assert!(out.contains("at most 9"), "the refusal must say 9:\n{out}");
}

#[test]
fn what_a_build_gives_the_name_is_what_the_files_it_writes_hold() {
    let (dir, path) = documents(&algorithm(4, ROOM), &machine(4, ROOM));
    let algorithm_path = dir.path().join("copies.scxml");
    // The statechart is generated without the algorithm it imports, so each is
    // generated by name, under the same limits.
    let produced = |given: &[&str]| -> (String, String) {
        let out = tempdir().expect("tempdir");
        for document in [&path, &algorithm_path] {
            let mut args: Vec<&str> = Vec::new();
            for limit in given {
                args.push("--limit");
                args.push(limit);
            }
            args.extend([
                "generate",
                "-l",
                "c",
                "-o",
                out.path().to_str().expect("utf-8"),
            ]);
            let (ok, text) = codegen(&args, document);
            assert!(ok, "{given:?} {}:\n{text}", document.display());
        }
        let machine = std::fs::read_to_string(out.path().join("probe_sm.h")).expect("the machine");
        let algorithm =
            std::fs::read_to_string(out.path().join("copies.h")).expect("the algorithm");
        (machine, algorithm)
    };
    let (machine_as_written, algorithm_as_written) = produced(&[]);
    assert!(
        algorithm_as_written.contains("items[4]"),
        "as written the algorithm holds four"
    );
    let (machine_moved, algorithm_moved) = produced(&["room=7"]);
    assert!(
        algorithm_moved.contains("items[7]") && !algorithm_moved.contains("items[4]"),
        "the algorithm's result holds seven:\n{algorithm_moved}"
    );
    assert!(
        machine_moved.contains("data[7]") && !machine_moved.contains("data[4]"),
        "the machine's list holds seven:\n{machine_moved}"
    );
    // A tree built larger is not the tree built as written: its `source-hash` is its own.
    let hash = |text: &str| -> String {
        text.lines()
            .find(|line| line.contains("source-hash:"))
            .expect("a header")
            .to_string()
    };
    assert_ne!(hash(&machine_as_written), hash(&machine_moved));
    assert_ne!(hash(&algorithm_as_written), hash(&algorithm_moved));
    // And the same numbers in another order are the same tree.
    let (again, _) = produced(&["room=7"]);
    assert_eq!(hash(&machine_moved), hash(&again));
}

/// A build writes its limits once, in a file each of its commands is given
/// (docs/adr/0050, the amendment of 2026-12-08): `--limits FILE` builds the
/// tree the same numbers on the command line build, a `--limit` beside the
/// file is laid over the file's number for its name, and the file is among
/// the files the run read, so a build that keeps a run's answer makes it
/// again when the file changes. Turns red if the file is not read, if the
/// file's number wins over the command line's, or if a run given the file
/// does not list it.
#[test]
fn a_limits_file_builds_what_the_same_limits_on_the_command_line_build() {
    let (dir, path) = documents(&algorithm(4, ROOM), &machine(4, ROOM));
    let file = dir.path().join("limits.json");
    std::fs::write(&file, r#"{"v": 1, "limits": {"room": 7}}"#).expect("write the limits file");
    let file = file.to_str().expect("utf-8").to_string();
    // The machine a run given `given` writes, and each line of the list of
    // what it read.
    let produced = |given: &[&str]| -> (String, Vec<String>) {
        let out = tempdir().expect("tempdir");
        let reads = out.path().join("probe.reads");
        let mut args: Vec<&str> = given.to_vec();
        args.extend([
            "--reads",
            reads.to_str().expect("utf-8"),
            "generate",
            "-l",
            "c",
            "-o",
            out.path().to_str().expect("utf-8"),
        ]);
        let (ok, text) = codegen(&args, &path);
        assert!(ok, "{given:?}:\n{text}");
        let machine = std::fs::read_to_string(out.path().join("probe_sm.h")).expect("the machine");
        let read: Vec<String> = std::fs::read_to_string(&reads)
            .expect("the list of what the run read")
            .lines()
            .map(str::to_string)
            .collect();
        (machine, read)
    };
    let hash = |text: &str| -> String {
        text.lines()
            .find(|line| line.contains("source-hash:"))
            .expect("a header")
            .to_string()
    };
    let (by_file, read_by_file) = produced(&["--limits", file.as_str()]);
    let (by_line, read_by_line) = produced(&["--limit", "room=7"]);
    assert!(
        by_file.contains("data[7]") && !by_file.contains("data[4]"),
        "the machine's list holds the seven the file gives:\n{by_file}"
    );
    assert_eq!(
        hash(&by_file),
        hash(&by_line),
        "one set of numbers is one tree, wherever the build writes it"
    );
    assert!(
        read_by_file.iter().any(|line| line == &file),
        "the run does not list the limits file it read: {read_by_file:?}"
    );
    assert!(
        !read_by_line.iter().any(|line| line == &file),
        "a run given no limits file lists one: {read_by_line:?}"
    );
    let (laid_over, _) = produced(&["--limits", file.as_str(), "--limit", "room=9"]);
    let (nine, _) = produced(&["--limit", "room=9"]);
    assert!(
        laid_over.contains("data[9]") && !laid_over.contains("data[7]"),
        "the command line's nine is laid over the file's seven:\n{laid_over}"
    );
    assert_eq!(hash(&laid_over), hash(&nine));
}

/// A C11 machine holds the storage of its calls of algorithms and of its loops itself, in
/// its `scratch`, and an algorithm writes its list into storage its caller holds
/// (docs/adr/0082), so no bound is held on a stack and none is refused: the machine and
/// the algorithm both take one far past what a stack holds, and the backends whose lists
/// live on the heap take the same. C++ holds a list in place (docs/adr/0086, section
/// 16.12), so it refuses the bound by the bytes it comes to on one stack.
///
/// The list a call returns costs a tick an element (docs/adr/0223, D5), so the largest of
/// the bounds is past the default budget of a call: the algorithm declares what it needs
/// as a term of the same limit, and without that it is refused by its cost and not by its
/// bytes.
#[test]
fn a_c11_build_takes_a_bound_no_stack_could_hold() {
    let undeclared = algorithm(4, ROOM);
    let declared = undeclared.replace(
        "  </sce:signature>",
        "    <sce:budget ticks=\"room=4 + 128\"/>\n  </sce:signature>",
    );
    assert_ne!(declared, undeclared, "the algorithm declares a budget");
    let (dir, path) = documents(&declared, &machine(4, ROOM));
    let algorithm_path = dir.path().join("copies.scxml");
    for given in ["room=200000", "room=300000", "room=16777216"] {
        for document in [&path, &algorithm_path] {
            let out = tempdir().expect("tempdir");
            let (ok, text) = codegen(
                &[
                    "--limit",
                    given,
                    "generate",
                    "-l",
                    "c",
                    "-o",
                    out.path().to_str().expect("utf-8"),
                ],
                document,
            );
            assert!(ok, "{}: C11 at {given}:\n{text}", document.display());
        }
    }
    let (dir, _path) = documents(&undeclared, &machine(4, ROOM));
    let (ok, out) = codegen(
        &["--limit", "room=16777216", "check", "-l", "c"],
        &dir.path().join("copies.scxml"),
    );
    assert!(
        !ok && out.contains("obligation/cost-over-budget")
            && !out.contains("codegen/inline-value-over-stack-budget"),
        "C11 refuses the undeclared cost and not the bytes:\n{out}"
    );
    for language in ["rust", "kotlin", "python"] {
        let (_dir, path) = documents(&algorithm(4, ROOM), &machine(4, ROOM));
        let (ok, out) = codegen(&["--limit", "room=300000", "check", "-l", language], &path);
        assert!(ok, "{language} takes the bound:\n{out}");
    }
    let (_dir, path) = documents(&algorithm(4, ROOM), &machine(4, ROOM));
    let (ok, out) = codegen(&["--limit", "room=300000", "check", "-l", "cpp"], &path);
    assert!(
        !ok && out.contains("codegen/inline-value-over-stack-budget")
            && out.contains("room=300000"),
        "C++ refuses the bound by its bytes on a stack:\n{out}"
    );
}

/// The frame of every function of the C11 shared to-do list (`todo_peer`, the machine of a
/// team's calendar) and of every algorithm it calls, as the compiler reports it
/// (`-fstack-usage`), built under the list limits `given`: by the file and the function,
/// the bytes and whether the compiler could bound them.
fn todo_peer_frames(given: &[(&str, u32)]) -> BTreeMap<(String, String), String> {
    let fixtures = repo_root().join("sce-build/tests/fixtures/static_datamodel");
    c11_frames(&fixtures, &fixtures.join("todo_peer.scxml"), given)
}

/// The frame of every function of the C11 machine `document`, its imports read
/// beside it under `input_root`, and of every algorithm it calls, as the compiler
/// reports it (`-fstack-usage`), built under the limits `given`: by the file and
/// the function, the bytes and whether the compiler could bound them.
fn c11_frames(
    input_root: &Path,
    document: &Path,
    given: &[(&str, u32)],
) -> BTreeMap<(String, String), String> {
    let fixtures = input_root;
    let out = tempdir().expect("tempdir");
    let limits: Vec<String> = given
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect();
    let mut args: Vec<&str> = Vec::new();
    for limit in &limits {
        args.extend(["--limit", limit.as_str()]);
    }
    args.extend([
        "generate",
        "--with-imports",
        "-l",
        "c11",
        "--input-root",
        fixtures.to_str().expect("utf-8"),
        "-o",
        out.path().to_str().expect("utf-8"),
    ]);
    let (ok, text) = codegen(&args, document);
    assert!(ok, "{} at {limits:?}:\n{text}", document.display());
    let cc = std::env::var("CC").unwrap_or_else(|_| "cc".to_string());
    let backends_c = repo_root().join("backends/c");
    let mut frames = BTreeMap::new();
    let sources: Vec<PathBuf> = std::fs::read_dir(out.path())
        .expect("the generated files")
        .map(|entry| entry.expect("an entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "c"))
        .collect();
    assert!(!sources.is_empty(), "no C file was generated at {limits:?}");
    for source in &sources {
        let object = source.with_extension("o");
        // Unoptimised, so that each function keeps a frame of its own and every local
        // of a bound is in it: one the optimiser dropped would not be seen.
        let compiled = Command::new(&cc)
            .args(["-std=c11", "-O0", "-fstack-usage", "-c", "-I"])
            .arg(out.path())
            .arg("-I")
            .arg(backends_c.join("runtime/include"))
            .arg("-I")
            .arg(backends_c.join("forge-runtime/include"))
            .arg(source)
            .arg("-o")
            .arg(&object)
            .output()
            .expect("the C compiler runs");
        assert!(
            compiled.status.success(),
            "{} compiles at {limits:?}:\n{}",
            source.display(),
            String::from_utf8_lossy(&compiled.stderr)
        );
        let usage = std::fs::read_to_string(object.with_extension("su"))
            .expect("the compiler wrote the frames it laid out");
        let file = source
            .file_name()
            .expect("a file name")
            .to_string_lossy()
            .into_owned();
        // `<file>:<line>:<column>:<function>\t<bytes>\t<qualifier>`: the line moves with
        // the text of a bound, the function does not.
        for line in usage.lines() {
            let mut columns = line.split('\t');
            let (Some(place), Some(bytes), Some(qualifier)) =
                (columns.next(), columns.next(), columns.next())
            else {
                panic!("a line of {file}'s frames this test cannot read: {line}");
            };
            let function = place.rsplit(':').next().expect("a function").to_string();
            frames.insert((file.clone(), function), format!("{bytes} {qualifier}"));
        }
    }
    frames
}

/// No frame of a C11 machine or of an algorithm it calls grows with a list's bound
/// (docs/adr/0082 §5). Built at the bounds of the to-do list's small build and at 64
/// times them, every function has the frame it had: a list of a bound is held by the
/// machine or by the caller, never by a call's frame, where a bound a team needs would
/// be a stack that is gone at the call.
#[test]
fn no_c11_frame_grows_with_a_list_bound() {
    let small = todo_peer_frames(&[("merge_values", 16), ("merge_entries", 48)]);
    let large = todo_peer_frames(&[("merge_values", 16 * 64), ("merge_entries", 48 * 64)]);
    // A comparison of nothing would pass: the machine's own functions are many.
    assert!(
        small.len() > 100,
        "only {} frames were read at the small bounds",
        small.len()
    );
    assert_eq!(
        small.keys().collect::<Vec<_>>(),
        large.keys().collect::<Vec<_>>(),
        "the two builds lay out the same functions"
    );
    let grown: Vec<String> = small
        .iter()
        .filter(|(function, frame)| large.get(*function) != Some(*frame))
        .map(|((file, function), frame)| {
            format!(
                "{file} {function}: {frame} -> {}",
                large[&(file.clone(), function.clone())]
            )
        })
        .collect();
    assert!(
        grown.is_empty(),
        "frames that grow with a list's bound:\n{}",
        grown.join("\n")
    );
}

/// No frame of a C11 machine grows with a map's bound either (docs/adr/0108, D4,
/// "Storage", and "Order of work", step 6): a map is reserved in the machine, the copy
/// a loop that writes its map walks is in its `scratch`, and a statement, a read, a
/// walk and the saved form each hold one entry at most in a frame. The statechart of
/// every read, statement and loop of a map (`fixtures/map/map_faces.scxml`), every map
/// and set of it bounded by one name and one of its loops writing the set it walks,
/// is built at that bound and at 64 times it, and every function has the frame it had.
/// The name `function` has at bound `to`, when it is an operation of a C11 map, set
/// or list type: the bound is the last number of the type's name, before the
/// operation's own. Any other function keeps its name.
fn at_bound(function: &str, from: u32, to: u32) -> String {
    let named_by_bound = function.starts_with("sce_static_map_")
        || function.starts_with("sce_static_set_")
        || function.starts_with("sce_static_list_");
    let from = format!("_{from}_");
    match function.rfind(&from).filter(|_| named_by_bound) {
        Some(at) => format!("{}_{to}_{}", &function[..at], &function[at + from.len()..]),
        None => function.to_string(),
    }
}

#[test]
fn no_c11_frame_grows_with_a_map_bound() {
    let map_fixtures = repo_root().join("sce-build/tests/fixtures/map");
    let dir = tempdir().expect("tempdir");
    for name in ["map_peer_key.scxml", "map_face.scxml"] {
        std::fs::copy(map_fixtures.join(name), dir.path().join(name)).expect("copy a schema");
    }
    let mut document =
        std::fs::read_to_string(map_fixtures.join("map_faces.scxml")).expect("the statechart");
    for (bound, named) in [
        (
            "map&lt;uint32, uint64&gt;[8]",
            "map&lt;uint32, uint64&gt;[face_max=4]",
        ),
        (
            "map&lt;string[8], bool&gt;[2]",
            "map&lt;string[8], bool&gt;[face_max=4]",
        ),
        ("set&lt;uint32&gt;[4]", "set&lt;uint32&gt;[face_max=4]"),
        (
            "map&lt;uint32, record:Face&gt;[4]",
            "map&lt;uint32, record:Face&gt;[face_max=4]",
        ),
        (
            "map&lt;uint32, uint64&gt;[16]",
            "map&lt;uint32, uint64&gt;[face_max=4]",
        ),
        (
            "<sce:put target=\"counts\" key=\"s\" expr=\"total\"/>",
            "<sce:remove target=\"seen\" key=\"s\"/>",
        ),
    ] {
        assert_eq!(document.matches(bound).count(), 1, "`{bound}` stands once");
        document = document.replacen(bound, named, 1);
    }
    let path = dir.path().join("map_faces.scxml");
    std::fs::write(&path, &document).expect("write the statechart");
    const SMALL: u32 = 4;
    const LARGE: u32 = SMALL * 64;
    let small = c11_frames(dir.path(), &path, &[("face_max", SMALL)]);
    // A map's type is named by its bound (`sce_static_map_uint32_uint64_4_t`), and so is
    // each operation of it, so an operation at the large bound is the function it was at
    // the small one under the small bound's name.
    let large: BTreeMap<(String, String), String> =
        c11_frames(dir.path(), &path, &[("face_max", LARGE)])
            .into_iter()
            .map(|((file, function), frame)| ((file, at_bound(&function, LARGE, SMALL)), frame))
            .collect();
    assert!(
        small.len() > 50,
        "only {} frames were read at the small bound",
        small.len()
    );
    assert_eq!(
        small.keys().collect::<Vec<_>>(),
        large.keys().collect::<Vec<_>>(),
        "the two builds lay out the same functions"
    );
    let grown: Vec<String> = small
        .iter()
        .filter(|(function, frame)| large.get(*function) != Some(*frame))
        .map(|((file, function), frame)| {
            format!(
                "{file} {function}: {frame} -> {}",
                large[&(file.clone(), function.clone())]
            )
        })
        .collect();
    assert!(
        grown.is_empty(),
        "frames that grow with a map's bound:\n{}",
        grown.join("\n")
    );
}

/// No frame of a C11 machine grows with the bound of a value its map holds either
/// (docs/adr/0108, D12 rule 2): a map whose value is a map, and one whose value is a
/// list, each put empty, written through its place, read, walked and saved where the
/// map holds the value, so the bound of the inner map and of the list is the machine's
/// storage and never a frame's. Each statechart (`static_map_nested.scxml`,
/// `static_map_list.scxml`), the bound of its map's value named wherever that type is
/// written, is built at that bound and at 64 times it, and every function has the frame
/// it had.
#[test]
fn no_c11_frame_grows_with_the_bound_of_a_value_a_map_holds() {
    let fixtures = repo_root().join("sce-build/tests/fixtures/static_datamodel");
    const SMALL: u32 = 2;
    const LARGE: u32 = SMALL * 64;
    for (name, bound, named) in [
        (
            "static_map_nested.scxml",
            "map&lt;uint32, int32&gt;[2]",
            "map&lt;uint32, int32&gt;[value_max=2]",
        ),
        (
            "static_map_list.scxml",
            "list&lt;uint16&gt;[3]",
            "list&lt;uint16&gt;[value_max=2]",
        ),
    ] {
        let dir = tempdir().expect("tempdir");
        let document = std::fs::read_to_string(fixtures.join(name)).expect("the statechart");
        // Every place of the value's type is named: a variable that takes the
        // value whole is of exactly its type (docs/adr/0108, D12 rule 6).
        assert!(document.contains(bound), "`{bound}` stands in {name}");
        let path = dir.path().join(name);
        std::fs::write(&path, document.replace(bound, named)).expect("write the statechart");
        let small = c11_frames(dir.path(), &path, &[("value_max", SMALL)]);
        // The type of the value is named by its bound, and so is the map's that
        // holds it (`sce_static_map_uint32_sce_static_list_uint16_2_2_t`), and each
        // operation of either.
        let large: BTreeMap<(String, String), String> =
            c11_frames(dir.path(), &path, &[("value_max", LARGE)])
                .into_iter()
                .map(|((file, function), frame)| ((file, at_bound(&function, LARGE, SMALL)), frame))
                .collect();
        // A comparison that never met the saved form of the value would pass.
        assert!(
            small
                .keys()
                .any(|(_, function)| function.ends_with("_saved_read")
                    && function.starts_with("sce_static_map_uint32_sce_static_")),
            "{name}: the saved form of the map of a nested value was not read: {:?}",
            small.keys().collect::<Vec<_>>()
        );
        assert_eq!(
            small.keys().collect::<Vec<_>>(),
            large.keys().collect::<Vec<_>>(),
            "{name}: the two builds lay out the same functions"
        );
        let grown: Vec<String> = small
            .iter()
            .filter(|(function, frame)| large.get(*function) != Some(*frame))
            .map(|((file, function), frame)| {
                format!(
                    "{file} {function}: {frame} -> {}",
                    large[&(file.clone(), function.clone())]
                )
            })
            .collect();
        assert!(
            grown.is_empty(),
            "{name}: frames that grow with the bound of a value a map holds:\n{}",
            grown.join("\n")
        );
    }
}

/// No frame of an algorithm a C11 machine lends its map to grows with the map's
/// bound either (docs/adr/0108, D4 "Storage" and D6 items 1 to 4): the
/// algorithm is lent the address of the machine's own storage, its map of its
/// own and the copy a walk that writes the table walks are storage the machine
/// holds for the call in its `scratch`, and each of its statements and reads
/// holds one entry at most in its frame. The statechart that hands an algorithm
/// its table of each peer's latest generation to write in place
/// (`static_map_take.scxml`), its table, the parameter it is lent to and the
/// algorithm's set bounded by one name, is built with every import at that bound and at 64 times it: the
/// algorithm's function is laid out in both, and every function has the frame
/// it had.
#[test]
fn no_c11_frame_grows_with_the_bound_of_a_map_an_algorithm_is_lent() {
    let fixtures = repo_root().join("sce-build/tests/fixtures/static_datamodel");
    let dir = tempdir().expect("tempdir");
    for name in [
        "schema_map_peer.scxml",
        "enum_take_kind.scxml",
        "schema_take_duplicate.scxml",
        "union_take_result.scxml",
    ] {
        std::fs::copy(fixtures.join(name), dir.path().join(name)).expect("copy an import");
    }
    // The algorithm holds a set of its own, bounded by the same name, and walks
    // the table with a body that removes from it, so it is handed the storage
    // of both: neither is any frame's.
    let algorithm = std::fs::read_to_string(fixtures.join("algorithm_take_generation.scxml"))
        .expect("the algorithm");
    assert_eq!(algorithm.matches("  <sce:body>").count(), 1, "one body");
    // The parameter states the most entries the algorithm takes, so it moves
    // with the table lent to it, or a larger table is refused.
    let taken = "map&lt;record:Zid, uint64&gt;[64]";
    assert_eq!(algorithm.matches(taken).count(), 1, "`{taken}` stands once");
    let algorithm = algorithm.replacen(taken, "map&lt;record:Zid, uint64&gt;[peer_max=2]", 1);
    let algorithm = algorithm.replacen(
        "  <sce:body>",
        "  <sce:body>\n    \
         <sce:var name=\"seen\" type=\"set&lt;uint32&gt;[peer_max=2]\"/>\n    \
         <sce:clear target=\"seen\"/>\n    \
         <sce:foreach in=\"resets\" item=\"held\" key=\"who\">\n      \
         <sce:if cond=\"held === 0\">\n        \
         <sce:remove target=\"resets\" key=\"who\"/>\n      \
         </sce:if>\n    \
         </sce:foreach>",
        1,
    );
    std::fs::write(
        dir.path().join("algorithm_take_generation.scxml"),
        algorithm,
    )
    .expect("write the algorithm");
    let bound = "map&lt;record:Peer, uint64&gt;[2]";
    let named = "map&lt;record:Peer, uint64&gt;[peer_max=2]";
    let document =
        std::fs::read_to_string(fixtures.join("static_map_take.scxml")).expect("the statechart");
    assert_eq!(document.matches(bound).count(), 1, "`{bound}` stands once");
    let path = dir.path().join("static_map_take.scxml");
    std::fs::write(&path, document.replacen(bound, named, 1)).expect("write the statechart");
    const SMALL: u32 = 2;
    const LARGE: u32 = SMALL * 64;
    let small = c11_frames(dir.path(), &path, &[("peer_max", SMALL)]);
    let large: BTreeMap<(String, String), String> =
        c11_frames(dir.path(), &path, &[("peer_max", LARGE)])
            .into_iter()
            .map(|((file, function), frame)| ((file, at_bound(&function, LARGE, SMALL)), frame))
            .collect();
    // A comparison that never met the algorithm would pass.
    assert!(
        small
            .keys()
            .any(|(_, function)| function == "take_generation"),
        "the algorithm's frame was not read: {:?}",
        small.keys().collect::<Vec<_>>()
    );
    assert_eq!(
        small.keys().collect::<Vec<_>>(),
        large.keys().collect::<Vec<_>>(),
        "the two builds lay out the same functions"
    );
    let grown: Vec<String> = small
        .iter()
        .filter(|(function, frame)| large.get(*function) != Some(*frame))
        .map(|((file, function), frame)| {
            format!(
                "{file} {function}: {frame} -> {}",
                large[&(file.clone(), function.clone())]
            )
        })
        .collect();
    assert!(
        grown.is_empty(),
        "frames that grow with the bound of a map an algorithm is lent:\n{}",
        grown.join("\n")
    );
}

#[test]
fn what_is_not_a_limit_is_refused_with_its_reason() {
    for (given, says) in [
        ("room", "name=N"),
        ("Room=4", "lower-case"),
        ("room=0", "positive"),
        ("room=4294967296", "32 bits"),
    ] {
        let (ok, out) = check(&machine(4, ROOM), &algorithm(4, ROOM), &[given]);
        assert!(!ok, "--limit {given} was taken:\n{out}");
        assert!(
            out.contains(says),
            "--limit {given} must say `{says}`:\n{out}"
        );
    }
    let (ok, out) = check(
        &machine(4, ROOM),
        &algorithm(4, ROOM),
        &["room=4", "room=5"],
    );
    assert!(!ok, "a name given twice was taken:\n{out}");
    assert!(out.contains("twice"), "{out}");
}

/// A schema whose text field holds `bound` bytes, its `sce:max-size` carrying `limit`.
fn labelled(bound: u32, limit: &str) -> String {
    format!(
        r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="labelled" sce:event-name="labelled">
  <datamodel>
    <data id="text" sce:type="string" sce:max-size="{bound}"{limit} sce:direction="in"/>
  </datamodel>
</scxml>
"##
    )
}

/// The statechart whose record of `labelled` starts at six bytes of text.
const STARTS_AT_SIX: &str = r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static">
  <sce:import kind="event-schema" src="labelled.scxml" as="Labelled"/>
  <datamodel>
    <data id="shown" sce:type="record:Labelled">
      <sce:set name="text" expr="'abcdef'"/>
    </data>
  </datamodel>
  <state id="s"/>
</scxml>
"##;

/// `check` of [`STARTS_AT_SIX`] beside `schema`, under the limits `given`.
fn check_labelled(schema: &str, given: &[&str]) -> (bool, String) {
    let dir = tempdir().expect("tempdir");
    std::fs::write(dir.path().join("labelled.scxml"), schema).expect("write schema");
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, STARTS_AT_SIX).expect("write probe");
    let mut args: Vec<&str> = Vec::new();
    for limit in given {
        args.push("--limit");
        args.push(limit);
    }
    args.extend(["check", "-l", "rust"]);
    codegen(&args, &path)
}

/// The text a schema's field holds is a bound a deployment moves as it moves a list: a
/// record of the schema holds it in a buffer of that size on every backend, and an event
/// of the schema carries it into one. A list of longer texts built for a server is the
/// same schema built with a larger number, not a copy of it.
#[test]
fn a_name_moves_the_text_a_schema_field_holds() {
    // Six bytes do not start in a field of four, named or not, when no number is given.
    let (ok, out) = check_labelled(&labelled(4, ROOM), &[]);
    assert!(!ok, "six bytes were taken into four:\n{out}");
    // Given eight, the field holds them; given five, it does not.
    let (ok, out) = check_labelled(&labelled(4, ROOM), &["room=8"]);
    assert!(ok, "the field moved to eight:\n{out}");
    let (ok, out) = check_labelled(&labelled(4, ROOM), &["room=5"]);
    assert!(!ok, "six bytes were taken into five:\n{out}");
    // A field that does not name the bound stays at four.
    let (ok, out) = check_labelled(&labelled(4, ""), &["room=8"]);
    assert!(!ok, "a field that names no bound moved:\n{out}");
}

/// The statechart of [`machine`] that also reads the bound its list names, as
/// `_x.limits.<read>` into `room` (docs/adr/0050).
fn reading_machine(bound: u32, read: &str) -> String {
    machine(bound, ROOM)
        .replace(
            r#"<data id="n" sce:type="uint8" expr="3"/>"#,
            r#"<data id="n" sce:type="uint8" expr="3"/>
    <data id="room" sce:type="uint32" expr="0" sce:direction="out"/>"#,
        )
        .replace(
            r#"<assign location="shown" expr="Copies(n, 2)"/>"#,
            &format!(
                r#"<assign location="shown" expr="Copies(n, 2)"/>
      <assign location="room" expr="_x.limits.{read}"/>"#
            ),
        )
}

/// What `generate -l <language>` writes for the statechart `text` beside the
/// algorithm, under the limits `given`, every file of it in one text.
fn generated_machine(text: &str, language: Language, given: &[&str]) -> String {
    let (dir, path) = documents(&algorithm(8, ROOM), text);
    let out = tempdir().expect("tempdir");
    let mut args: Vec<&str> = Vec::new();
    for limit in given {
        args.push("--limit");
        args.push(limit);
    }
    args.extend([
        "generate",
        "-l",
        language.canonical_name(),
        "--go-module-prefix",
        "example.test/generated",
        "-o",
        out.path().to_str().expect("utf-8"),
    ]);
    let (ok, written) = codegen(&args, &path);
    assert!(ok, "{language:?} {given:?}:\n{written}");
    let mut text = String::new();
    let mut pending = vec![out.path().to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).expect("the output directory") {
            let file = entry.expect("an entry").path();
            if file.is_dir() {
                pending.push(file);
            } else {
                text.push_str(&std::fs::read_to_string(&file).unwrap_or_default());
            }
        }
    }
    drop(dir);
    text
}

/// A statechart reads a bound by the name `sce:limit` gives it, `_x.limits.<name>`,
/// and a machine declares each bound it names as a typed constant a host reads: one
/// number, the build's, for the read, the constant and the buffer, so `--limit`
/// moves the three together (docs/adr/0050).
#[test]
fn a_statechart_reads_a_bound_by_its_name_and_a_host_reads_its_constant() {
    let (ok, out) = check(&reading_machine(8, "room"), &algorithm(8, ROOM), &[]);
    assert!(ok, "a read of a bound the statechart names:\n{out}");
    for &language in Language::ALL {
        let written = limit_constant(language, "room", 8);
        let moved = limit_constant(language, "room", 9);
        let as_written = generated_machine(&reading_machine(8, "room"), language, &[]);
        assert!(
            as_written.contains(&written) && !as_written.contains("_x.limits"),
            "{language:?}: the machine declares `{written}` and reads the number:\n{as_written}"
        );
        let built = generated_machine(&reading_machine(8, "room"), language, &["room=9"]);
        assert!(
            built.contains(&moved),
            "{language:?}: `--limit room=9` moves the constant to `{moved}`:\n{built}"
        );
    }
    // docs/adr/0150, D1: a machine that fetches over HTTP declares the five
    // bounds its records name and the two of the transport its host reads, on
    // every backend, and `--limit` moves the one it names.
    for &language in Language::ALL {
        let as_written = generated_machine(FETCHING, language, &[]);
        let built = generated_machine(FETCHING, language, &["http_response_body=65536"]);
        for (name, number) in HTTP_BOUNDS {
            let written = limit_constant(language, name, number);
            assert!(
                as_written.contains(&written),
                "{language:?}: the machine declares `{written}`:\n{as_written}"
            );
            let moved = if name == "http_response_body" {
                limit_constant(language, name, 65536)
            } else {
                written
            };
            assert!(
                built.contains(&moved),
                "{language:?}: `--limit http_response_body=65536` declares `{moved}`:\n{built}"
            );
        }
    }
}

/// The bounds a machine that fetches over HTTP is served at, with the numbers
/// the library gives them (docs/adr/0150, D1).
const HTTP_BOUNDS: [(&str, u32); 7] = [
    ("http_url", 2048),
    ("http_request_headers", 2048),
    ("http_request_body", 16384),
    ("http_response_headers", 4096),
    ("http_response_body", 16384),
    ("http_response_head", 65536),
    ("http_stream_body", 67_108_864),
];

/// A statechart that fetches over HTTP with the library's records.
const FETCHING: &str = r##"<?xml version="1.0"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="idle" datamodel="sce-static" name="probe">
  <sce:import kind="event-schema" src="sce:std/host/http_fetch_request.scxml" as="Request"/>
  <sce:import kind="event-schema" src="sce:std/host/http_fetch_result.scxml" as="Result"/>
  <datamodel>
    <data id="status" sce:type="uint16" expr="0" sce:direction="out"/>
  </datamodel>
  <state id="idle">
    <transition event="go" target="asking"/>
  </state>
  <state id="asking">
    <invoke type="sce-host-http-fetch" id="fetch" sce:request="Request" sce:result="Result">
      <param name="method" expr="'GET'"/>
      <param name="url" expr="'https://api.example.com/items'"/>
      <param name="headers" expr="''"/>
      <param name="body" expr="''"/>
    </invoke>
    <transition event="done.invoke.fetch" target="idle">
      <assign location="status" expr="_event.data.status"/>
    </transition>
  </state>
</scxml>
"##;

/// The declaration of the bound `name` at `number` that `language` writes
/// for the machine `probe` ([`a_statechart_reads_a_bound_by_its_name_and_a_host_reads_its_constant`]).
fn limit_constant(language: Language, name: &str, number: u32) -> String {
    let upper = name.to_uppercase();
    match language {
        Language::Rust => format!("pub const {upper}: u32 = {number};"),
        Language::Kotlin => format!("const val {upper}: UInt = {number}u"),
        Language::Cpp => format!("static constexpr std::uint32_t {upper} = {number};"),
        Language::Go => {
            let pascal: String = name
                .split('_')
                .map(|word| {
                    let mut chars = word.chars();
                    chars
                        .next()
                        .map(|first| first.to_ascii_uppercase().to_string() + chars.as_str())
                        .unwrap_or_default()
                })
                .collect();
            format!("const ProbeLimit{pascal} uint32 = {number}")
        }
        Language::Python => format!("{upper}: int = {number}"),
        Language::C11 => format!("#define PROBE_LIMIT_{upper} UINT32_C({number})"),
        Language::Swift => format!("public static let {upper}: UInt32 = {number}"),
    }
}

/// A read of a name no element of the statechart names is refused, naming the ones
/// it does, and so is a name two of its elements resolve to two numbers.
#[test]
fn a_read_of_a_bound_the_statechart_does_not_name_is_refused() {
    let (ok, out) = check(&reading_machine(8, "rooms"), &algorithm(8, ROOM), &[]);
    assert!(!ok, "a read of an unnamed bound was taken:\n{out}");
    assert!(
        out.contains("rooms") && out.contains("_x.limits"),
        "the refusal names the read:\n{out}"
    );
    let twice = reading_machine(8, "room").replace(
        r#"<data id="room" sce:type="uint32" expr="0" sce:direction="out"/>"#,
        r#"<data id="room" sce:type="uint32" expr="0" sce:direction="out"/>
    <data id="other" sce:type="list&lt;uint8&gt;" sce:capacity="16" sce:limit="room"/>"#,
    );
    let (ok, out) = check(&twice, &algorithm(8, ROOM), &[]);
    assert!(!ok, "a read of a name given two numbers was taken:\n{out}");
    assert!(out.contains("8 and 16"), "the refusal names both:\n{out}");
}

/// An algorithm reads the bounds it names the same way.
#[test]
fn an_algorithm_reads_a_bound_by_its_name() {
    let reading = algorithm(8, ROOM).replace(
        r#"<sce:while cond="i &lt; count" max-iter="8">"#,
        r#"<sce:while cond="i &lt; count &amp;&amp; i &lt; _x.limits.room" max-iter="8">"#,
    );
    assert_ne!(reading, algorithm(8, ROOM), "the algorithm reads the bound");
    let check_algorithm = |text: &str| -> (bool, String) {
        let (dir, _) = documents(text, &machine(8, ROOM));
        codegen(&["check", "-l", "rust"], &dir.path().join("copies.scxml"))
    };
    let (ok, out) = check_algorithm(&reading);
    assert!(ok, "an algorithm reads the bound it names:\n{out}");
    let (ok, out) = check_algorithm(&reading.replace("_x.limits.room", "_x.limits.rooms"));
    assert!(
        !ok,
        "a read of a bound the algorithm does not name was taken:\n{out}"
    );
    assert!(out.contains("rooms"), "the refusal names the read:\n{out}");
}

/// A standard walk holds no list its input's length sizes beside its answer, so
/// it fails only where the answer does, at the bound the build gives it:
/// `sce:std/merge/merkle_prune` reads its digest at an index where it stands,
/// holding only where each of its 31 depths begins, and its answer, of
/// `merge_digest`, moves to 4096 when the build does. A working list of the
/// digest's nodes would fail `capacity-exceeded` on the bounded backends for a
/// digest longer than the answer whose kept nodes fit, at any bound. The walks
/// of `sce:std/acl`, whose entries and memberships no bound states, hold no
/// working list at all.
#[test]
fn a_standard_walk_holds_no_list_its_input_sizes() {
    let generated = |document: &str, language: Language| -> String {
        let document = repo_root().join("stdlib").join(document);
        let limits = sce_build::limits::Limits::none()
            .with("merge_digest", 4096)
            .expect("a limit");
        let _scope = sce_build::limits::scope(&limits);
        let output = compile_forge_file(&document, language, &[], &ForgeCompileOptions::default())
            .unwrap_or_else(|e| panic!("{} at merge_digest=4096: {e}", language.canonical_name()));
        output
            .files
            .into_iter()
            .map(|(_, text)| text)
            .collect::<Vec<_>>()
            .join("\n")
    };
    let c11 = generated("merge/merkle_prune.scxml", Language::C11);
    let answer = c11
        .split("typedef struct {")
        .find(|declared| declared.contains("} merkle_prune_list_t;"))
        .unwrap_or_else(|| panic!("the answer is declared:\n{c11}"));
    assert!(
        answer.contains("items[4096];"),
        "the answer moves with `merge_digest`:\n{c11}"
    );
    assert!(
        !c11.contains("items[2048]"),
        "a list stayed at the bound the document writes:\n{c11}"
    );
    let work = c11
        .split("typedef struct {")
        .find(|declared| declared.contains("} merkle_prune_work_t;"))
        .unwrap_or_else(|| panic!("the work is declared:\n{c11}"));
    assert!(
        work.contains("uint32_t items[32];") && !work.contains("items[4096]"),
        "the work holds where each depth begins, and nothing the digest sizes:\n{work}"
    );
    let rust = generated("merge/merkle_prune.scxml", Language::Rust);
    assert!(
        rust.contains("BoundedList::<u32, 32, SceStorage>::with_capacity(32)"),
        "the body holds where each depth begins:\n{rust}"
    );
    assert!(
        rust.contains(", 4096, SceStorage>"),
        "the answer moves with `merge_digest`:\n{rust}"
    );
    for held in ["BoundedList::<u64", "BoundedList::<u32, 4096"] {
        assert!(
            !rust.contains(held),
            "merkle_prune holds a list the digest sizes, `{held}`:\n{rust}"
        );
    }
    for walk in ["acl/acl_granted.scxml", "acl/acl_membership.scxml"] {
        let c11 = generated(walk, Language::C11);
        assert!(
            !c11.contains("_work_t"),
            "{walk} holds a working list:\n{c11}"
        );
    }
}

/// A codec whose length is held in a `uint32` and whose payload's bound names the
/// limit `frame`: the bound of a foreign frame (docs/adr/0077 section 8), which a
/// deployment sizes to the largest block it sends.
const NAMED_FRAME: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="codec" sce:default-endian="little" name="framed">
  <datamodel>
    <sce:field id="payload_len" sce:type="uint32" sce:byte="0" sce:bit-size="32"/>
    <sce:field id="payload" sce:type="bytes" sce:byte="4" sce:bit-size="length-ref"
               sce:length-field="payload_len" sce:max-size="frame=1024"/>
  </datamodel>
</scxml>
"#;

/// Every file `generate -l rust` writes for the codec `text` under the limits
/// `given`, in one text.
fn generated_codec(text: &str, given: &[&str]) -> String {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("framed.scxml");
    std::fs::write(&path, text).expect("write the codec");
    let out = tempdir().expect("tempdir");
    let mut args: Vec<&str> = Vec::new();
    for limit in given {
        args.push("--limit");
        args.push(limit);
    }
    args.extend([
        "generate",
        "-l",
        "rust",
        "-o",
        out.path().to_str().expect("utf-8"),
    ]);
    let (ok, written) = codegen(&args, &path);
    assert!(ok, "{given:?}:\n{written}");
    // In the order of their names, so the first header is the same file's in
    // every run.
    let mut files: Vec<PathBuf> = Vec::new();
    let mut pending = vec![out.path().to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).expect("the output directory") {
            let file = entry.expect("an entry").path();
            if file.is_dir() {
                pending.push(file);
            } else {
                files.push(file);
            }
        }
    }
    files.sort();
    files
        .iter()
        .map(|file| std::fs::read_to_string(file).unwrap_or_default())
        .collect()
}

/// A codec field's bound names a limit as a list's does (docs/adr/0077 section 8):
/// `--limit` moves it, the size the generated codec states is read from the number
/// the build gave, and a tree built larger is not the tree built as written.
#[test]
fn a_name_moves_the_bound_of_a_codec_field_and_the_size_read_from_it() {
    let as_written = generated_codec(NAMED_FRAME, &[]);
    assert!(
        as_written.contains("pub const MAX_ENCODED_BYTES: usize = 1028;"),
        "as written the frame is its length and 1024 bytes:\n{as_written}"
    );
    let moved = generated_codec(NAMED_FRAME, &["frame=262148"]);
    assert!(
        moved.contains("pub const MAX_ENCODED_BYTES: usize = 262152;")
            && !moved.contains("pub const MAX_ENCODED_BYTES: usize = 1028;"),
        "`frame=262148` moves the frame to its length and 262148 bytes:\n{moved}"
    );
    let hash = |text: &str| -> String {
        text.lines()
            .find(|line| line.contains("source-hash:"))
            .expect("a header")
            .to_string()
    };
    assert_ne!(hash(&as_written), hash(&moved));
}

/// A bound that writes `=` and is no `name=N` (here a number below one) names no
/// limit, and `check` refuses it on the attribute that writes it.
#[test]
fn a_malformed_named_bound_is_refused() {
    let malformed =
        NAMED_FRAME.replace(r#"sce:max-size="frame=1024""#, r#"sce:max-size="frame=0""#);
    assert_ne!(malformed, NAMED_FRAME, "the payload's bound is malformed");
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("framed.scxml");
    std::fs::write(&path, &malformed).expect("write the codec");
    let (ok, out) = codegen(&["check", "-l", "rust"], &path);
    assert!(!ok, "a malformed named bound was taken:\n{out}");
    assert!(
        out.contains("validation/attribute-rule-violated") && out.contains("sce:max-size"),
        "the refusal names the attribute:\n{out}"
    );
}

const SCE_NS: &str = "http://sce.dev/ext";

/// Every named bound the repository's own documents write, with its number: a
/// `[name=N]` in a type (docs/adr/0086, read by the build's own type reader at any
/// depth of the type), a `name=N` in a bound attribute (docs/adr/0077 section 8),
/// a limit a loop's `max-iter` names, and a legacy `sce:limit` beside the
/// attribute it names, which the build still reads as a synonym.
fn limits_the_repository_writes() -> BTreeMap<String, Vec<(PathBuf, u32)>> {
    let mut found: BTreeMap<String, Vec<(PathBuf, u32)>> = BTreeMap::new();
    for root in ["stdlib", "sce-build/tests/fixtures/static_datamodel"] {
        let mut pending = vec![repo_root().join(root)];
        while let Some(dir) = pending.pop() {
            for entry in std::fs::read_dir(&dir).expect("a directory") {
                let path = entry.expect("an entry").path();
                if path.is_dir() {
                    pending.push(path);
                    continue;
                }
                if path.extension().is_none_or(|e| e != "scxml") {
                    continue;
                }
                let text = std::fs::read_to_string(&path).expect("a document");
                let doc = roxmltree::Document::parse(&text).expect("a document that parses");
                for node in doc.descendants().filter(|n| n.is_element()) {
                    for (name, bound) in named_bounds_in_types(&path, node)
                        .into_iter()
                        .chain(named_bounds_in_attributes(&path, node))
                        .chain(named_limits_of_a_loop(&path, node))
                        .chain(legacy_named_bound(&path, node))
                    {
                        found.entry(name).or_default().push((path.clone(), bound));
                    }
                }
            }
        }
    }
    found
}

/// The named bounds of the types an element writes: `sce:type` on a datamodel
/// variable, and `type` on an element of the SCE namespace (an algorithm's return,
/// parameter and local, a record's field). `type` on an SCXML element names an I/O
/// processor or an invoked service, not a value type, and is not read. Only a type
/// that writes a name (`=` appears in the grammar only inside `[name=N]`) is read,
/// so a fixture that holds a malformed type on purpose is not this test's concern;
/// a type that writes a name and does not read is.
fn named_bounds_in_types(path: &Path, node: roxmltree::Node) -> Vec<(String, u32)> {
    let in_sce = node.tag_name().namespace() == Some(SCE_NS);
    let written = [
        node.attribute((SCE_NS, "type")),
        in_sce.then(|| node.attribute("type")).flatten(),
    ];
    let mut named = Vec::new();
    for text in written.into_iter().flatten().filter(|t| t.contains('=')) {
        let ty = WrittenType::read(text).unwrap_or_else(|refusal| {
            panic!(
                "{}: the type `{text}` names a bound and does not read: {}",
                path.display(),
                refusal.rule()
            )
        });
        ty.resolve_limits(&mut |name, max| {
            named.push((name.to_string(), max));
            max
        });
    }
    named
}

/// A legacy `sce:limit="name"` with the number of the attribute beside it.
fn legacy_named_bound(path: &Path, node: roxmltree::Node) -> Option<(String, u32)> {
    let name = node.attribute((SCE_NS, "limit"))?;
    let bound = node
        .attribute("capacity")
        .or_else(|| node.attribute((SCE_NS, "capacity")))
        .or_else(|| node.attribute("returns-max-size"))
        .or_else(|| node.attribute((SCE_NS, "max-size")))
        .unwrap_or_else(|| {
            panic!(
                "{}: sce:limit=\"{name}\" is beside no capacity, returns-max-size or max-size",
                path.display()
            )
        })
        .parse::<u32>()
        .expect("a bound is a number");
    Some((name.to_string(), bound))
}

/// The bounds an element's bound attributes name in their own value, `name=N`
/// (docs/adr/0077 section 8): a codec field's or a content-line entry's
/// `sce:max-size`, `sce:max-count` and `sce:max-values`, a repeat's
/// `max-count` and a chain's `max-depth`, read by the build's own reader.
fn named_bounds_in_attributes(path: &Path, node: roxmltree::Node) -> Vec<(String, u32)> {
    let written = [
        node.attribute((SCE_NS, "max-size")),
        node.attribute((SCE_NS, "max-count")),
        node.attribute((SCE_NS, "max-values")),
        node.attribute("max-count"),
        node.attribute("max-depth"),
    ];
    written
        .into_iter()
        .flatten()
        .filter_map(|text| {
            let bound = Bound::named_in_attribute(text)?.unwrap_or_else(|_| {
                panic!(
                    "{}: the bound `{text}` names a limit and does not read",
                    path.display()
                )
            });
            Some((bound.limit.expect("a named bound has its name"), bound.max))
        })
        .collect()
}

/// An algorithm whose one loop over `data` is held to `max-iter` one pass past
/// the limit `merge_values` (docs/adr/0169, the amendment of 2026-12-22): its
/// counter rises only in a branch, so its condition counts nothing and its
/// cost is `12*merge_values + 23` ticks, within the 7000 it declares as
/// written (6167) and past them at `merge_values=1024` (12311).
const A_LOOP_ONE_PASS_PAST_A_LIMIT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe" version="1.0">
  <sce:signature>
    <sce:param name="data" type="bytes[64]"/>
    <sce:return type="uint16"/>
    <sce:budget ticks="7000"/>
  </sce:signature>
  <sce:body>
    <sce:var name="s" type="uint16" init="0"/>
    <sce:var name="i" type="uint32" init="0"/>
    <sce:while cond="i &lt; len(data)" max-iter="merge_values=512 + 1">
      <sce:if cond="s &gt; 3">
        <sce:assign target="i" expr="i + 1"/>
      </sce:if>
    </sce:while>
    <sce:return expr="s"/>
  </sce:body>
</scxml>
"#;

/// A loop's `max-iter` written as a term of a named limit moves with the
/// number `--limit` gives the limit, and the cost of the loop with it: the
/// document is accepted as written and refused past its budget at
/// `merge_values=1024`, the term and the limit named. Turns red if the
/// reader of `max-iter` reads the number written for the limit rather than
/// the build's, or reads the term as a number its cost does not move with.
#[test]
fn a_loops_bound_written_as_a_term_of_a_limit_moves_with_the_limit() {
    let dir = tempdir().expect("tempdir");
    let path = dir.path().join("probe.scxml");
    std::fs::write(&path, A_LOOP_ONE_PASS_PAST_A_LIMIT).expect("write the algorithm");
    let (ok, out) = codegen(&["check", "-l", "rust"], &path);
    assert!(ok, "513 passes are within the budget:\n{out}");
    let (ok, out) = codegen(
        &["--limit", "merge_values=1024", "check", "-l", "rust"],
        &path,
    );
    assert!(!ok, "1025 passes are past the budget:\n{out}");
    assert!(
        out.contains("obligation/cost-over-budget") && out.contains("merge_values"),
        "the refusal names the budget and the limit the cost moved with:\n{out}"
    );
}

/// The limits a loop's `max-iter` names in the term it is written as
/// (docs/adr/0169, the amendment of 2026-12-22), read by the build's own
/// reader: `merge_values=512 + 1` names `merge_values` at 512. A number, and
/// an expression of a generic's bound parameters, names none.
fn named_limits_of_a_loop(path: &Path, node: roxmltree::Node) -> Vec<(String, u32)> {
    let Some(text) = node
        .attribute("max-iter")
        .filter(|text| text.contains('=') && !text.contains('$'))
    else {
        return Vec::new();
    };
    limit_term::read(text, false)
        .unwrap_or_else(|refused| {
            panic!(
                "{}: the max-iter `{text}` names a limit and does not read: {refused}",
                path.display()
            )
        })
        .limits
}

#[test]
fn the_bounds_of_the_repository_that_share_a_name_write_one_number() {
    let found = limits_the_repository_writes();
    assert!(!found.is_empty(), "the repository names no bound");
    for (name, sites) in &found {
        assert!(
            name.chars().next().is_some_and(|c| c.is_ascii_lowercase())
                && name
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
            "`{name}` is not a name `--limit` can give a number"
        );
        let first = sites[0].1;
        for (path, bound) in sites {
            assert_eq!(
                *bound,
                first,
                "the bound named `{name}` is {first} in {} and {bound} in {}: one name is one bound",
                sites[0].0.display(),
                path.display()
            );
        }
    }
}
