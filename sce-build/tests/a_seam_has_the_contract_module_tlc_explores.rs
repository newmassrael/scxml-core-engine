// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A seam has a contract module, the TLA+ module whose reachable abstract
//! states and world states TLC writes as the table a harness reads, and the
//! configuration of the run that explores it (docs/adr/0170, D4 and the
//! amendment of order step 2, item 10).
//!
//! # What is held
//!
//! - `sce-codegen contract-module` writes, from the standard library's
//!   `link_tx`, the module and the configuration committed as
//!   `docs/formal/LinkTx.tla` and `docs/formal/LinkTx.cfg`, line for line, which
//!   `docs/formal/models.json` declares a run of. `UPDATE_GOLDEN=1` writes them
//!   again.
//! - The fixture `every_form` writes each form of the module: the domain of
//!   each bounded type, the initial records, the init's precondition and its
//!   postcondition on its one success, an action per operation that leaves
//!   every field its frame does not list unchanged, `old` read before
//!   the call, a slice and a length, and the integers the configuration
//!   explores beside the ones the initial values write.
//! - No configuration a seam of the tree writes holds a negative integer,
//!   which TLC's configuration cannot read: each bound the run explores at is
//!   a definition of the module, and the configuration binds its constant to
//!   it by name.
//! - An element of a fixed array is read at its index plus one, and the
//!   expression language's quotient and remainder, truncated toward zero, are
//!   the operators the module defines for them.
//! - A construct with no translation, and a name the module or TLA+ takes, is
//!   refused by name, and no module is written.
//! - A seam of no abstract state and no world state, and a document that is
//!   no seam, has no module, and the command refuses it.
//! - A seam above another (the fixture `transport`, over `link_tx`) holds the
//!   state of the seam below in its world's record, starts it as the init below
//!   leaves it, and frames each field below an action does not list; it has a
//!   module even with no state of its own.
//! - The frame of `transport` and the frame below it are bounded by one name,
//!   `frame_max`: a deployment that gives it 2048 reads both at 2048, above and
//!   below, and one that gives it none reads both at the 64 written.
//! - A value that may be absent is a sequence of no element or of the one
//!   value it holds, and a list of a count a sequence of lengths up to its
//!   bound and `MaxListLength` (the fixture `inquiry`, docs/adr/0170, the
//!   amendment for a value that may be absent): `null` is `<<>>`, `x.value`
//!   the first element, `x ?? d` that element or `d`, and a value that is
//!   never absent is the sequence of it where it is compared with one that may
//!   be.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use sce_build::limits::Limits;
use sce_build::{seam_contract_module_file, ForgeCompileOptions};

fn codegen_bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_sce-codegen"))
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// `sce-codegen contract-module <args>`, run from the repository root.
fn contract_module(args: &[&str]) -> Output {
    Command::new(codegen_bin())
        .arg("contract-module")
        .args(args)
        .current_dir(repo_root())
        .output()
        .expect("run sce-codegen")
}

/// Hold what `contract-module <args>` writes for `link_tx` to the committed
/// file `docs/formal/<file>` (written again under `UPDATE_GOLDEN=1`).
fn link_tx_writes(args: &[&str], file: &str) {
    let output = contract_module(args);
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let actual = String::from_utf8(output.stdout).expect("the module is UTF-8");
    let golden = repo_root().join("docs/formal").join(file);
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(&golden, &actual).expect("write the golden");
        return;
    }
    let expected = std::fs::read_to_string(&golden)
        .unwrap_or_else(|e| panic!("{}: {e} (UPDATE_GOLDEN=1 writes it)", golden.display()));
    assert_eq!(
        actual,
        expected,
        "{} is not what link_tx writes",
        golden.display()
    );
}

#[test]
fn link_tx_writes_the_committed_contract_module() {
    link_tx_writes(&["stdlib/link/link_tx.scxml"], "LinkTx.tla");
}

#[test]
fn link_tx_writes_the_committed_configuration() {
    link_tx_writes(&["--config", "stdlib/link/link_tx.scxml"], "LinkTx.cfg");
}

/// The module and the configuration of the document at `path`, which must
/// have them.
fn module_of(path: &Path) -> (String, String) {
    let written = seam_contract_module_file(path, &[], &ForgeCompileOptions::default())
        .unwrap_or_else(|e| panic!("{} is refused: {}", path.display(), e.error))
        .unwrap_or_else(|| panic!("{} has no contract module", path.display()));
    (written.text, written.config)
}

/// Every line of `expected` is a line of `text`, apart from its indentation.
fn holds_lines(text: &str, expected: &[&str]) {
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    for line in expected {
        assert!(lines.contains(line), "no line `{line}` in:\n{text}");
    }
}

#[test]
fn every_form_writes_each_form_of_the_module() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/seam/every_form.scxml");
    let (text, config) = module_of(&path);
    assert!(text.starts_with("---- MODULE EveryForm ----\n"), "{text}");
    assert!(text.ends_with("\n====\n"), "{text}");
    holds_lines(
        &text,
        &[
            "EXTENDS Integers, Sequences",
            "CONSTANTS ByteValues, MaxBytesLength, IntValues",
            "ExploredByteValues == {0, 1}",
            "ExploredMaxBytesLength == 2",
            "ExploredIntValues == {-3, -1, 0, 1, 2, 3}",
            "VARIABLES state, world",
            "vars == <<state, world>>",
            "TxResultValues == {\"sent\", \"dropped\"}",
            "Uint32Values == {v \\in IntValues : 0 =< v}",
            "Uint8Values == {v \\in IntValues : 0 =< v /\\ v =< 255}",
            "Int16Values == {v \\in IntValues : -32768 =< v /\\ v =< 32767}",
            "Bytes16 == BytesUpTo(16)",
            "StateInitial == [open |-> FALSE, count |-> -3, last |-> \"dropped\", marks |-> <<1, 2, 3>>]",
            "WorldInitial == [sent |-> <<>>, lent |-> 0]",
            // The init: its parameter, its precondition, and its postcondition
            // on its one success, which chooses the fields it names.
            "/\\ \\E budget \\in Uint32Values :",
            "/\\ budget > 0",
            "/\\ \\E result \\in {\"ready\"} :",
            "/\\ world \\in [sent : {WorldInitial.sent}, lent : Uint8Values]",
            "/\\ IF (result = \"ready\") THEN (world.lent = 0) ELSE TRUE",
            // `tx`: the fields its postconditions name are chosen, every
            // other field is kept, and `old` reads before the call.
            "\\E frame \\in Bytes16 :",
            "/\\ state.open /\\ (Len(frame) > 2)",
            "/\\ state' \\in [open : {state.open}, count : Int16Values, last : TxResultValues, marks : {state.marks}]",
            "/\\ world' \\in [sent : Bytes16, lent : {world.lent}]",
            "/\\ IF (result = \"sent\") THEN (SubSeq(world'.sent, 0 + 1, 2) = SubSeq(frame, 0 + 1, 2)) ELSE (world'.sent = world.sent)",
            "/\\ (state'.last = result) /\\ (state'.count = (state.count + 1))",
            // `close`: no result, the world unchanged.
            "/\\ state' \\in [open : BOOLEAN, count : {state.count}, last : {state.last}, marks : {state.marks}]",
            "/\\ UNCHANGED world",
            "/\\ ~state'.open",
            "\\/ Tx",
            "\\/ Close",
            "Spec == Init /\\ [][Next]_vars",
        ],
    );
    // A world call is no action: what the world answers is the operation's.
    for absent in ["Borrow", "Release", "Quot(", "Rem("] {
        assert!(!text.contains(absent), "{absent} in:\n{text}");
    }
    holds_lines(
        &config,
        &[
            "SPECIFICATION Spec",
            "CHECK_DEADLOCK FALSE",
            "CONSTANTS",
            "ByteValues <- ExploredByteValues",
            "MaxBytesLength <- ExploredMaxBytesLength",
            "IntValues <- ExploredIntValues",
        ],
    );
}

/// Every seam document of the tree: the standard library's, the fixtures'
/// and the seam conformance crate's.
fn seam_documents() -> Vec<PathBuf> {
    let root = repo_root();
    let mut dirs = vec![
        root.join("stdlib"),
        root.join("sce-build/tests/fixtures/seam"),
        root.join("backends/rust/seam-conformance/documents"),
    ];
    let mut found = Vec::new();
    while let Some(dir) = dirs.pop() {
        let entries = std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
        for entry in entries {
            let path = entry.expect("a directory entry").path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|ext| ext == "scxml") {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// A configuration of TLC names constants and values of its own grammar,
/// which holds no negative integer: TLC refuses `IntValues = {-1, 0, 1}`
/// ("expecting }") before it explores anything. Every configuration a seam of
/// the tree writes binds each bound to the definition of its module by name,
/// which the module defines. Turns red if the configuration writes a bound's
/// value again (`config.push` of `IntValues = {..}` in
/// `seam_model::Writer::module`), or binds a name the module does not define.
#[test]
fn no_configuration_a_seam_writes_holds_a_negative_integer() {
    let mut modules = Vec::new();
    for path in seam_documents() {
        let Ok(Some(written)) =
            seam_contract_module_file(&path, &[], &ForgeCompileOptions::default())
        else {
            continue;
        };
        for line in written.config.lines().map(str::trim) {
            if line.starts_with("\\*") {
                continue;
            }
            assert!(
                !line.replace("<-", "").contains('-'),
                "{}: the configuration writes `{line}`:\n{}",
                path.display(),
                written.config
            );
            if let Some((_, name)) = line.split_once("<-") {
                let defined = format!("\n{} == ", name.trim());
                assert!(
                    written.text.contains(&defined),
                    "{}: the configuration binds `{line}` to no definition of the module:\n{}",
                    path.display(),
                    written.text
                );
            }
        }
        modules.push(written.module);
    }
    for expected in ["LinkTx", "EveryForm", "Transport"] {
        assert!(
            modules.iter().any(|module| module == expected),
            "no configuration of {expected} was read: {modules:?}"
        );
    }
}

/// A seam named `probe` whose root holds `body`, importing the two standard
/// enumerations a case may name, written as `probe.scxml` in `dir`.
fn probe(dir: &Path, body: &str) -> PathBuf {
    let path = dir.join("probe.scxml");
    std::fs::write(
        &path,
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="seam" name="probe">
  <sce:import kind="enum" src="sce:std/link/tx_result.scxml" as="tx_result"/>
  <sce:import kind="enum" src="sce:std/seam/init_outcome.scxml" as="init_outcome"/>
{body}
</scxml>
"#
        ),
    )
    .expect("write the probe");
    path
}

/// What the contract module of the probe of `body` is refused with.
fn refusal(body: &str) -> String {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = probe(dir.path(), body);
    match seam_contract_module_file(&path, &[], &ForgeCompileOptions::default()) {
        Ok(written) => panic!("a module was written: {written:?}"),
        Err(refused) => refused.error.to_string(),
    }
}

/// An element of a fixed array is the sequence's element at the index plus
/// one, and the array's domain is the function from its indices.
#[test]
fn an_element_of_an_array_is_read_at_its_index_plus_one() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = probe(
        dir.path(),
        r#"  <sce:state>
    <sce:field name="marks" type="list&lt;uint8&gt;[3..3]" initial="1,2,3"/>
  </sce:state>
  <sce:operation name="mark">
    <sce:param name="at" type="uint8"/>
    <sce:modifies field="marks"/>
    <sce:ensure cond="marks[0] === at"/>
  </sce:operation>"#,
    );
    let (text, _) = module_of(&path);
    holds_lines(
        &text,
        &[
            "Uint8Array3 == [1..3 -> Uint8Values]",
            "VARIABLES state",
            "vars == <<state>>",
            "\\E at \\in Uint8Values :",
            "/\\ state' \\in [marks : Uint8Array3]",
            "/\\ state'.marks[0 + 1] = at",
        ],
    );
    for absent in ["WorldInitial", "world'", "UNCHANGED world"] {
        assert!(!text.contains(absent), "{absent} in:\n{text}");
    }
}

/// A text is explored as the byte string of its UTF-8 bytes (the amendment of
/// docs/adr/0170 for a call that carries a byte string and a text): its domain
/// is the byte strings up to its bound, it starts as the empty sequence, and
/// `len` measures it as `Len`. Red if `Writer::domain` refuses a text, or
/// gives it a domain of its own.
#[test]
fn a_text_is_explored_as_the_byte_string_of_its_bytes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = probe(
        dir.path(),
        r#"  <sce:state>
    <sce:field name="note" type="string[4]" initial=""/>
  </sce:state>
  <sce:operation name="name" result="string[4]">
    <sce:param name="given" type="string[4]"/>
    <sce:require cond="len(given) &gt; 0"/>
    <sce:modifies field="note"/>
    <sce:ensure cond="result === given &amp;&amp; note === given"/>
  </sce:operation>"#,
    );
    let (text, _) = module_of(&path);
    holds_lines(
        &text,
        &[
            "CONSTANTS ByteValues, MaxBytesLength",
            "Bytes4 == BytesUpTo(4)",
            "StateInitial == [note |-> <<>>]",
            "\\E given \\in Bytes4 :",
        ],
    );
    assert!(text.contains("Len(given) > 0"), "{text}");
}

/// The expression language's quotient and remainder are truncated toward
/// zero, and TLA+'s `\\div` floors: each is written through the operator
/// the module defines, defined only where it is used.
#[test]
fn a_quotient_and_a_remainder_are_truncated_toward_zero() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = probe(
        dir.path(),
        r#"  <sce:state>
    <sce:field name="count" type="int16" initial="0"/>
  </sce:state>
  <sce:operation name="step">
    <sce:modifies field="count"/>
    <sce:ensure cond="count === old(count) % 3 + old(count) / 2"/>
  </sce:operation>"#,
    );
    let (text, _) = module_of(&path);
    holds_lines(
        &text,
        &[
            "Quot(a, b) ==",
            "LET q == (IF a < 0 THEN -a ELSE a) \\div (IF b < 0 THEN -b ELSE b)",
            "IN IF (a < 0) = (b < 0) THEN q ELSE -q",
            "Rem(a, b) == a - b * Quot(a, b)",
            "/\\ state'.count = (Rem(state.count, 3) + Quot(state.count, 2))",
        ],
    );
}

/// A construct of a contract with no translation is refused by name, and no
/// module of the rest is written.
#[test]
fn a_construct_with_no_translation_is_refused_by_name() {
    let why = refusal(
        r#"  <sce:state>
    <sce:field name="count" type="int16" initial="0"/>
  </sce:state>
  <sce:operation name="step">
    <sce:modifies field="count"/>
    <sce:ensure cond="count === (old(count) &amp; 3)"/>
  </sce:operation>"#,
    );
    assert!(
        why.contains("seam 'probe': its contract module (docs/adr/0170, D4)")
            && why.contains("has no translation of `&`"),
        "{why}"
    );
}

/// A name the module writes for the seam that the module or TLA+ takes is
/// refused: an operation `next` would be the action `Next`, and a parameter
/// `vars` would bind the module's tuple of its variables.
#[test]
fn a_name_the_module_takes_is_refused() {
    let state = r#"  <sce:state>
    <sce:field name="open" type="bool" initial="true"/>
  </sce:state>"#;
    let why = refusal(&format!(
        r#"{state}
  <sce:operation name="next">
    <sce:modifies field="open"/>
    <sce:ensure cond="!open"/>
  </sce:operation>"#
    ));
    assert!(
        why.contains("cannot name the action of the operation `next` `Next`"),
        "{why}"
    );
    let why = refusal(&format!(
        r#"{state}
  <sce:operation name="tx">
    <sce:param name="vars" type="uint8"/>
    <sce:require cond="open"/>
  </sce:operation>"#
    ));
    assert!(
        why.contains("cannot bind the parameter `vars` of the operation `tx`"),
        "{why}"
    );
}

/// A seam of no abstract state and no world state has a contract of its
/// arguments alone and no state to explore, and a document that is no seam
/// has no contract module: the library answers `None` for each, and the
/// command refuses each.
#[test]
fn a_seam_of_no_state_and_a_document_of_another_kind_have_no_module() {
    let dir = tempfile::tempdir().expect("tempdir");
    let pure = probe(
        dir.path(),
        r#"  <sce:operation name="tx" result="enum:tx_result">
    <sce:param name="frame" type="bytes[8]"/>
  </sce:operation>"#,
    );
    let enumeration = repo_root().join("stdlib/link/tx_result.scxml");
    for path in [&pure, &enumeration] {
        let written = seam_contract_module_file(path, &[], &ForgeCompileOptions::default())
            .unwrap_or_else(|e| panic!("{} is refused: {}", path.display(), e.error));
        assert!(written.is_none(), "{}: {written:?}", path.display());
        let output = contract_module(&[path.to_str().expect("a UTF-8 path")]);
        assert!(!output.status.success(), "{}", path.display());
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("is no such seam"), "{stderr}");
    }
}

/// An action's frame is the list its operation declares (docs/adr/0170, the
/// amendment "the frame is stated", item 3), not the fields its
/// postconditions name: `peek` reads `count` after the call and lists
/// nothing, so it leaves the state unchanged, and `take` lists `count` and
/// names it only inside `old`, so it chooses it. Turns red if the action's
/// frame is inferred from its postconditions again (`op.frame()` in
/// `seam_model::Writer::action` given way to the fields the clauses name).
#[test]
fn an_action_s_frame_is_the_list_its_operation_declares() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = probe(
        dir.path(),
        r#"  <sce:state>
    <sce:field name="count" type="int16" initial="0"/>
  </sce:state>
  <sce:operation name="peek" result="int16">
    <sce:ensure cond="result === count"/>
  </sce:operation>
  <sce:operation name="take" result="int16">
    <sce:modifies field="count"/>
    <sce:ensure cond="result === old(count)"/>
  </sce:operation>"#,
    );
    let (text, _) = module_of(&path);
    let peek = text
        .split("\nPeek ==")
        .nth(1)
        .and_then(|rest| rest.split("\nTake ==").next())
        .unwrap_or_else(|| panic!("no action Peek before Take in:\n{text}"));
    holds_lines(peek, &["/\\ UNCHANGED state"]);
    assert!(!peek.contains("state' \\in"), "{peek}");
    let take = text
        .split("\nTake ==")
        .nth(1)
        .unwrap_or_else(|| panic!("no action Take in:\n{text}"));
    holds_lines(take, &["/\\ state' \\in [count : Int16Values]"]);
    assert!(!take.contains("UNCHANGED state"), "{take}");
}

/// A seam written above another composes the module of the seam below as its
/// world (docs/adr/0170, the amendment for the first seam written above
/// another, item 2): the world's record holds the state of the seam below,
/// the world starts in a state the init below leaves, and an action lists
/// what it changes below in its frame as it lists any other field of its world.
#[test]
fn a_seam_above_another_composes_the_module_below_as_its_world() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/seam/transport.scxml");
    let (text, _) = module_of(&path);
    assert!(text.starts_with("---- MODULE Transport ----\n"), "{text}");
    holds_lines(
        &text,
        &[
            "VARIABLES state, world",
            "LinkWorlds == [sent : Bytes64, frames : Uint64Values]",
            "LinkStates == [open : BOOLEAN, world : LinkWorlds]",
            "LinkStart(Below) ==",
            "/\\ Below.open = TRUE",
            "/\\ \\E WorldBefore \\in LinkWorlds :",
            "/\\ WorldBefore.sent = <<>>",
            "/\\ WorldBefore.frames = 0",
            "/\\ Below.world = WorldBefore",
            "Worlds == [link : LinkStates]",
            "StateInitial == [ready |-> FALSE]",
            // The init: from a world whose seam below starts as its init
            // leaves it, a world its own init names nothing of.
            "/\\ \\E WorldBefore \\in Worlds :",
            "/\\ LinkStart(WorldBefore.link)",
            "/\\ world = WorldBefore",
            // `send`: what it reads and names below, by its path.
            "\\E frame \\in Bytes64 :",
            "/\\ state.ready /\\ world.link.open",
            "/\\ world' \\in [link : [open : {world.link.open}, \
             world : [sent : Bytes64, frames : Uint64Values]]]",
            "/\\ IF (result = \"sent\") THEN (world'.link.world.sent = frame) \
             ELSE (world'.link.world.sent = world.link.world.sent)",
            // The count below: one frame more on `sent`, as it was on
            // `dropped`.
            "/\\ IF (result = \"sent\") \
             THEN (world'.link.world.frames = (world.link.world.frames + 1)) \
             ELSE (world'.link.world.frames = world.link.world.frames)",
            // `start` names nothing below.
            "/\\ UNCHANGED world",
        ],
    );
    assert!(
        !text.contains("WorldInitial"),
        "a world that holds a seam below starts in Worlds:\n{text}"
    );
}

/// The module of `transport` read under `limits`.
fn transport_module(limits: &Limits) -> String {
    let _limits = sce_build::limits::scope(limits);
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/seam/transport.scxml");
    module_of(&path).0
}

/// A frame below takes the bound the deployment gives the frame above, since
/// both are bounded by one name (docs/adr/0170, the amendment for the first
/// seam written above another, item 4): `transport` and `link_tx` below it
/// write their frames `bytes[frame_max=64]`, so a deployment that gives
/// `frame_max` 2048 explores the frame `send` takes and the bytes the world
/// below last sent over one set, `Bytes2048`, and no byte string of another
/// width. Turns red if a seam's frame below is written as a number again
/// (`stdlib/link/link_tx.scxml` back to `bytes[64]`), which leaves the world
/// below at `Bytes64` under any limit, or if a seam below is read without the
/// deployment's limits.
#[test]
fn a_frame_below_takes_the_bound_the_deployment_gives_the_frame_above() {
    let moved = transport_module(&Limits::parse(["frame_max=2048"]).expect("a limit"));
    holds_lines(
        &moved,
        &[
            "Bytes2048 == BytesUpTo(2048)",
            "LinkWorlds == [sent : Bytes2048, frames : Uint64Values]",
            "\\E frame \\in Bytes2048 :",
            "/\\ world' \\in [link : [open : {world.link.open}, \
             world : [sent : Bytes2048, frames : Uint64Values]]]",
        ],
    );
    assert!(
        !moved.contains("Bytes64"),
        "a byte string below at the written width under frame_max=2048:\n{moved}"
    );
    let written = transport_module(&Limits::none());
    holds_lines(
        &written,
        &[
            "LinkWorlds == [sent : Bytes64, frames : Uint64Values]",
            "\\E frame \\in Bytes64 :",
        ],
    );
    assert!(
        !written.contains("Bytes2048"),
        "a limit of no deployment moved a bound:\n{written}"
    );
}

/// A contract above reads a field of the seam below through the path its
/// typing reads it by, `world.link.world.sent`, and a world that holds a seam
/// below has a module even where the seam has no state of its own.
#[test]
fn a_seam_of_no_state_of_its_own_above_another_has_a_module() {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = probe(
        dir.path(),
        r#"  <sce:import kind="seam" src="sce:std/link/link_tx.scxml" as="link"/>
  <sce:operation name="send" result="enum:tx_result">
    <sce:param name="frame" type="bytes[64]"/>
    <sce:require cond="world.link.open"/>
    <sce:modifies field="world.link.world.sent"/>
    <sce:ensure cond="result === tx_result.sent ? world.link.world.sent === frame : true"/>
  </sce:operation>"#,
    );
    let (text, _) = module_of(&path);
    holds_lines(
        &text,
        &[
            "VARIABLES world",
            "/\\ world \\in Worlds",
            "/\\ LinkStart(world.link)",
            "/\\ world.link.open",
        ],
    );
}

/// A value that may be absent and a list of a count in the contract module
/// (docs/adr/0170, the amendment for a value that may be absent, item 5). The
/// first is explored as a sequence of no element or of the one value it holds,
/// over its element's domain; the second as a sequence of its elements of each
/// length up to its bound and `MaxListLength`, the constant the configuration
/// binds to the module's `ExploredMaxListLength`, a text as the byte string of
/// its bytes. `null` is `<<>>`, `x.value` is `x[1]`, `x ?? d` is that element
/// or `d`, a present value compared with one that may be absent is the
/// sequence of it, and an element is read at its index plus one.
///
/// Red if `Writer::domain` in `formal::seam_model` gives either type no
/// domain or a list the domain of a fixed array, if `Writer::literal` starts
/// a value that may be absent as its bare value, if `Writer::term` reads
/// `null`, `.value` or `??` otherwise, if a present value beside an optional
/// one is compared bare (never equal: a number is no sequence), or if the
/// module binds no bound of a list's length.
#[test]
fn a_value_that_may_be_absent_and_a_list_of_a_count_are_explored_as_sequences() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/seam/inquiry.scxml");
    let (text, config) = module_of(&path);
    assert!(text.starts_with("---- MODULE Inquiry ----\n"), "{text}");
    holds_lines(
        &text,
        &[
            "CONSTANTS ByteValues, MaxBytesLength, IntValues, MaxListLength",
            "ExploredIntValues == {-1, 0, 1, 2, 3}",
            "ExploredMaxListLength == 2",
            "ListsUpTo(S, n) ==",
            "UNION {[1..k -> S] : k \\in 0..(IF n < MaxListLength THEN n ELSE MaxListLength)}",
            "Bytes8 == BytesUpTo(8)",
            "Bytes8List2 == ListsUpTo(Bytes8, 2)",
            "Uint16List4 == ListsUpTo(Uint16Values, 4)",
            "Uint32Optional == {<<>>} \\cup {<<v>> : v \\in Uint32Values}",
            "Uint16Optional == {<<>>} \\cup {<<v>> : v \\in Uint16Values}",
            "TxResultOptional == {<<>>} \\cup {<<v>> : v \\in TxResultValues}",
            "StateInitial == [last |-> <<>>, limit |-> <<3>>, marks |-> <<1, 2>>]",
            "WorldInitial == [asked |-> <<>>, classes |-> <<>>, label |-> <<>>]",
            // `begin`: its precondition, the fields it lists, its
            // postcondition.
            "/\\ (age = <<>>) \\/ (age[1] > 0)",
            "/\\ (IF age = <<>> THEN 60 ELSE age[1]) >= 1",
            "/\\ (Len(codes) > 0) /\\ (codes[0 + 1] > 0)",
            "/\\ state' \\in [last : TxResultOptional, limit : {state.limit}, marks : Uint16List4]",
            "/\\ world' \\in [asked : Uint32Optional, classes : Bytes8List2, label : {world.label}]",
            "/\\ (world'.asked = age) /\\ (world'.classes = wanted)",
            "/\\ (state'.marks = codes) /\\ (state'.limit = <<3>>)",
            "/\\ (state'.last = <<>>) \\/ (state'.last = <<\"sent\">>)",
            "/\\ IF (result # <<>>) THEN (result[1] = codes[0 + 1]) ELSE TRUE",
            "/\\ (Len(world'.classes) = 0) \\/ (Len(world'.classes[0 + 1]) =< 8)",
            // `tag`: a text and a byte string that may be absent, each the
            // sequence of no element or of the byte string it holds.
            "Bytes4 == BytesUpTo(4)",
            "Bytes8Optional == {<<>>} \\cup {<<v>> : v \\in Bytes8}",
            "Bytes4Optional == {<<>>} \\cup {<<v>> : v \\in Bytes4}",
            "/\\ (given = <<>>) \\/ (Len(given[1]) > 0)",
            "/\\ Len(IF given = <<>> THEN fallback ELSE given[1]) =< 8",
            "/\\ (seal = <<>>) \\/ (Len(seal[1]) = 4)",
            "/\\ UNCHANGED state",
            "/\\ world' \\in [asked : {world.asked}, classes : {world.classes}, label : Bytes8Optional]",
            "/\\ world'.label = given",
            "/\\ (result = <<>>) \\/ ((result = given) \\/ (result[1] = fallback))",
        ],
    );
    for bound in [
        "age \\in Uint32Optional",
        "wanted \\in Bytes8List2",
        "codes \\in Uint16List4",
        "result \\in Uint16Optional",
        "given \\in Bytes8Optional",
        "seal \\in Bytes4Optional",
        "fallback \\in Bytes8",
        "result \\in Bytes8Optional",
    ] {
        assert!(text.contains(bound), "no `{bound}` in:\n{text}");
    }
    holds_lines(
        &config,
        &[
            "ByteValues <- ExploredByteValues",
            "MaxBytesLength <- ExploredMaxBytesLength",
            "IntValues <- ExploredIntValues",
            "MaxListLength <- ExploredMaxListLength",
        ],
    );
}

/// A seam of no list of a count binds no bound of one: the module of
/// `every_form`, whose `marks` is a fixed array, defines no `ListsUpTo` and
/// its configuration no `MaxListLength`, so every module written before the
/// amendment for a value that may be absent is written as it was. Red if
/// `Writer::domain` reads a fixed array as a list of a count.
#[test]
fn a_seam_of_no_list_of_a_count_binds_no_bound_of_one() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/seam/every_form.scxml");
    let (text, config) = module_of(&path);
    for absent in ["ListsUpTo", "MaxListLength", "Optional"] {
        assert!(!text.contains(absent), "{absent} in:\n{text}");
        assert!(!config.contains(absent), "{absent} in:\n{config}");
    }
}

/// The two branches of a conditional are one kind of value in the module, a
/// sequence where either may be absent: a conditional one of whose branches
/// alone may be is refused by name, never written as a sequence beside a
/// number. Red if `Writer::term` writes the conditional as it writes one of
/// two present values.
#[test]
fn a_conditional_one_of_whose_branches_alone_may_be_absent_is_refused() {
    let why = refusal(
        r#"  <sce:state>
    <sce:field name="last" type="optional&lt;uint8&gt;" initial="null"/>
  </sce:state>
  <sce:operation name="put">
    <sce:param name="flag" type="bool"/>
    <sce:param name="age" type="optional&lt;uint8&gt;"/>
    <sce:modifies field="last"/>
    <sce:ensure cond="last === (flag ? age : 3)"/>
  </sce:operation>"#,
    );
    assert!(
        why.contains("seam 'probe': its contract module (docs/adr/0170, D4)")
            && why.contains(
                "has no translation of a conditional one of whose branches alone may be absent"
            ),
        "{why}"
    );
}
