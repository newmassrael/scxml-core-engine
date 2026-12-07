// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A seam generates its interface in Rust and C11, the languages of the
//! checkers that prove its bodies, and every other backend refuses it by name
//! (docs/adr/0170, D2).
//!
//! # What is held
//!
//! - The standard library's `link_tx` and the fixture `every_form`, a seam of
//!   every form the interface writes, generate the units committed beside the
//!   fixture under `expected/`, line for line. `UPDATE_GOLDEN=1` writes them
//!   again.
//! - Every backend but Rust and C11 refuses a seam, naming it and the
//!   decision.
//! - A name of the document that the interface would spell as a word the
//!   language reserves, or as a name one scope of the interface holds already,
//!   is refused in the language that spells it so, and accepted in the other.
//! - A seam of no abstract state has no state type, no initial state and no
//!   abstraction function, and keeps its representation invariant; a seam of
//!   no init has no init.
//! - The Rust unit's checked caller (docs/adr/0170, the amendment of order
//!   step 6, items 5 and 7) checks the clauses that read only an operation's
//!   parameters and result, and the time it returns within, and leaves the
//!   clauses over the abstract state or the world to the body's proof. Every
//!   operation is a call, since a handle stands in no operation.
//! - A seam above another (the fixture `transport`, over `link_tx`) holds
//!   the checked caller of the seam below in its world, by the import's alias,
//!   and C11, which has no checked call, refuses it by name.
//! - A record an operation answers (the fixture `answer`, docs/adr/0170, the
//!   amendment in order step 5) is the payload of its event schema, brought
//!   in by its import's line, and the caller reads it field by field.

use std::path::{Path, PathBuf};

use sce_build::forge::codegen_matrix::SEAM_BACKENDS;
use sce_build::generator::Language;
use sce_build::{compile_forge_with_imports, DocumentLabel, ForgeCompileOptions};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The fixtures of this test and, under `expected/`, the units they generate.
fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/seam")
}

/// The one file `language` generates from `content`, named by the stem
/// `label`, as `(file name, source)`; or the refusal, as its text.
fn generate(
    content: &str,
    label: &str,
    language: Language,
    base_dir: &Path,
) -> Result<(String, String), String> {
    let output = compile_forge_with_imports(
        content,
        DocumentLabel::symmetric(label),
        language,
        base_dir,
        &ForgeCompileOptions::default(),
    )
    .map_err(|e| e.error.to_string())?;
    assert_eq!(
        output.files.len(),
        1,
        "a seam is one unit: {:?}",
        output
            .files
            .iter()
            .map(|(name, _)| name)
            .collect::<Vec<_>>()
    );
    Ok(output.files.into_iter().next().expect("one file"))
}

/// Generate the document at `source` in `language`, whose unit is a file of
/// `extension`, and hold the unit to its golden,
/// `expected/<stem>.<extension>` (written again under `UPDATE_GOLDEN=1`).
fn holds_its_golden(source: &Path, language: Language, extension: &str) {
    let stem = source.file_stem().and_then(|s| s.to_str()).expect("a stem");
    let content = std::fs::read_to_string(source).expect("read the seam");
    let base_dir = source.parent().expect("a directory");
    let (name, actual) = generate(&content, stem, language, base_dir)
        .unwrap_or_else(|why| panic!("{stem} ({language:?}) is refused: {why}"));
    assert_eq!(name, format!("{stem}.{extension}"));
    let golden = fixture_dir().join(format!("expected/{stem}.{extension}"));
    let actual = format!("{}\n", actual.trim());
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(&golden, &actual).expect("write the golden");
        return;
    }
    let expected = std::fs::read_to_string(&golden)
        .unwrap_or_else(|e| panic!("{}: {e} (UPDATE_GOLDEN=1 writes it)", golden.display()));
    assert_eq!(
        actual,
        format!("{}\n", expected.trim()),
        "{} is not what {stem} generates ({language:?})",
        golden.display()
    );
}

/// The standard library's seam, the example docs/adr/0170 writes.
fn link_tx() -> PathBuf {
    repo_root().join("stdlib/link/link_tx.scxml")
}

#[test]
fn link_tx_generates_the_committed_rust_interface() {
    holds_its_golden(&link_tx(), Language::Rust, "rs");
}

#[test]
fn link_tx_generates_the_committed_c11_header() {
    holds_its_golden(&link_tx(), Language::C11, "h");
}

#[test]
fn every_form_generates_the_committed_rust_interface() {
    holds_its_golden(
        &fixture_dir().join("every_form.scxml"),
        Language::Rust,
        "rs",
    );
}

#[test]
fn every_form_generates_the_committed_c11_header() {
    holds_its_golden(&fixture_dir().join("every_form.scxml"), Language::C11, "h");
}

/// Every backend but the lanes of a seam, Rust and C11, reads and checks a
/// seam and refuses to generate it, naming the seam and the decision.
#[test]
fn every_other_backend_refuses_a_seam_by_name() {
    let content = std::fs::read_to_string(link_tx()).expect("read link_tx");
    let base_dir = repo_root().join("stdlib/link");
    let others: Vec<Language> = Language::ALL
        .iter()
        .copied()
        .filter(|language| !SEAM_BACKENDS.contains(language))
        .collect();
    assert!(!others.is_empty(), "every backend generates a seam");
    for language in others {
        let why = generate(&content, "link_tx", language, &base_dir)
            .err()
            .unwrap_or_else(|| panic!("{language:?} generated a seam"));
        assert!(
            why.contains("seam 'link_tx'") && why.contains("docs/adr/0170, D2"),
            "{language:?}: {why}"
        );
    }
}

/// A seam named `name` whose root holds `body`, importing the two standard
/// enumerations a case may name.
fn seam(name: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="seam" name="{name}">
  <sce:import kind="enum" src="sce:std/link/tx_result.scxml" as="tx_result"/>
  <sce:import kind="enum" src="sce:std/seam/init_outcome.scxml" as="init_outcome"/>
{body}
</scxml>
"#
    )
}

/// The unit `language` generates from the seam `probe` of `body`, or the
/// refusal.
fn probe(body: &str, language: Language) -> Result<String, String> {
    generate(&seam("probe", body), "probe", language, &fixture_dir()).map(|(_, source)| source)
}

/// What `probe` refuses `body` with in `language`, which must refuse it.
fn refusal(body: &str, language: Language) -> String {
    match probe(body, language) {
        Ok(source) => panic!("{language:?} generated what it should refuse:\n{source}"),
        Err(why) => why,
    }
}

/// A name the interface spells as a word the language reserves is refused in
/// that language alone: Rust spells an operation as its own method name, so
/// `match` is refused there, and C11 as `probe_match`; C11 spells a
/// parameter as itself, so `unsigned` is refused there, and Rust takes it.
#[test]
fn a_name_a_language_reserves_is_refused_in_that_language_alone() {
    let operation = r#"  <sce:operation name="match"/>"#;
    let why = refusal(operation, Language::Rust);
    assert!(
        why.contains("seam 'probe'")
            && why.contains("the operation `match` is `match` in Rust, a word Rust reserves"),
        "{why}"
    );
    let header = probe(operation, Language::C11).expect("C11 takes an operation named match");
    assert!(
        header.contains("void probe_match(probe_t *self, probe_world_t *world);"),
        "{header}"
    );

    let parameter = r#"  <sce:operation name="tx">
    <sce:param name="unsigned" type="uint8"/>
  </sce:operation>"#;
    let why = refusal(parameter, Language::C11);
    assert!(
        why.contains(
            "the parameter `unsigned` of the operation `tx` is `unsigned` in C11, \
             a word C11 reserves"
        ),
        "{why}"
    );
    let unit = probe(parameter, Language::Rust).expect("Rust takes a parameter named unsigned");
    assert!(
        unit.contains("fn tx(&mut self, world: &mut W, unsigned: u8);"),
        "{unit}"
    );
}

/// A name the interface writes itself, the receiver `self`, is no name of the
/// document and is not judged as one: every operation is generated with it.
/// A parameter of the document spelled so is refused where it meets it, as a
/// word Rust reserves and as the implementation C11 passes by that name.
#[test]
fn the_interface_s_own_receiver_is_held_and_never_judged_as_the_document_s() {
    let parameter = r#"  <sce:operation name="tx">
    <sce:param name="self" type="uint8"/>
  </sce:operation>"#;
    let why = refusal(parameter, Language::Rust);
    assert!(
        why.contains(
            "the parameter `self` of the operation `tx` is `self` in Rust, a word Rust reserves"
        ),
        "{why}"
    );
    let why = refusal(parameter, Language::C11);
    assert!(
        why.contains(
            "the implementation and the parameter `self` of the operation `tx` are both \
             `self` in C11"
        ),
        "{why}"
    );
}

/// Two names of the document that the interface spells alike are refused in
/// both languages; a name that meets one of the interface's own is refused
/// where it meets it, so an operation `invariant` is C11's
/// `probe_invariant` and is refused there, and in Rust it is a method of
/// the operations' trait, apart from the abstraction's.
#[test]
fn names_the_interface_spells_alike_are_refused_where_they_meet() {
    let twins = r#"  <sce:operation name="txFrame"/>
  <sce:operation name="tx_frame"/>"#;
    let why = refusal(twins, Language::Rust);
    assert!(
        why.contains(
            "the operation `txFrame` and the operation `tx_frame` are both `tx_frame` in Rust"
        ),
        "{why}"
    );
    let why = refusal(twins, Language::C11);
    assert!(
        why.contains(
            "the operation `txFrame` and the operation `tx_frame` are both \
             `probe_tx_frame` in C11"
        ),
        "{why}"
    );

    let invariant = r#"  <sce:operation name="invariant"/>"#;
    let why = refusal(invariant, Language::C11);
    assert!(
        why.contains(
            "the invariant and the operation `invariant` are both `probe_invariant` in C11"
        ),
        "{why}"
    );
    let unit = probe(invariant, Language::Rust).expect("Rust takes an operation named invariant");
    assert!(
        unit.contains("fn invariant(&mut self, world: &mut W);")
            && unit.contains("fn invariant(&self) -> bool {"),
        "{unit}"
    );
}

/// A seam of no abstract state writes no state type, no initial state and no
/// abstraction function, and keeps the representation invariant; its init
/// names no initial state, and a seam of no init has none.
#[test]
fn a_seam_of_no_state_keeps_its_invariant_alone() {
    let operation = r#"  <sce:operation name="tx" result="enum:tx_result">
    <sce:param name="frame" type="bytes[8]"/>
  </sce:operation>"#;
    let init = r#"  <sce:init result="enum:init_outcome">
    <sce:fails outcome="refused"/>
  </sce:init>"#;
    let with_init = format!("{init}\n{operation}");

    let unit = probe(&with_init, Language::Rust).expect("Rust generates the seam");
    for absent in ["ProbeState", "fn initial()", "fn abstract_state"] {
        assert!(!unit.contains(absent), "{absent}:\n{unit}");
    }
    assert!(
        unit.contains("fn init(world: &mut W) -> Result<Self, init_outcome::InitOutcome>;")
            && unit.contains(
                "The initialisation: `Ok` with the implementation's state, or the declared"
            )
            && unit.contains("pub trait ProbeAbstraction {")
            && unit.contains("fn invariant(&self) -> bool {"),
        "{unit}"
    );

    let header = probe(&with_init, Language::C11).expect("C11 generates the seam");
    for absent in ["probe_state_t", "probe_initial_state", "probe_abstract("] {
        assert!(!header.contains(absent), "{absent}:\n{header}");
    }
    assert!(
        header.contains("InitOutcome_t probe_init(probe_t *self, probe_world_t *world);")
            && header.contains("bool probe_invariant(const probe_t *self);"),
        "{header}"
    );

    let unit = probe(operation, Language::Rust).expect("Rust generates the seam");
    assert!(!unit.contains("fn init("), "{unit}");
    let header = probe(operation, Language::C11).expect("C11 generates the seam");
    assert!(!header.contains("probe_init("), "{header}");
}

/// A text is held in place as a byte string is (the amendment of docs/adr/0170
/// for a call that carries a byte string and a text): Rust names it
/// `<Seam>Text<N>`, the portable bounded text, takes it by reference and
/// starts a field of it empty, and its caller measures it by its UTF-8 bytes;
/// C11 holds it in the buffer of its bound a `sce-static` machine holds one
/// in, taken by a pointer to the caller's. Red if a text is refused as a type
/// a seam does not take (`forge::seam::admits`), if Rust passes it by value
/// (`RustNames::param`), or if C11 writes no buffer of its bound.
#[test]
fn a_text_is_held_in_place_and_passed_by_reference_in_both_languages() {
    let operation = r#"  <sce:state>
    <sce:field name="note" type="string[8]" initial=""/>
  </sce:state>
  <sce:operation name="tag" result="string[16]">
    <sce:param name="name" type="string[8]"/>
    <sce:param name="frame" type="bytes[4]"/>
    <sce:require cond="len(name) &gt; 0"/>
  </sce:operation>"#;
    let unit = probe(operation, Language::Rust).unwrap_or_else(|why| panic!("{why}"));
    for expected in [
        "pub type ProbeText8 = ::sce_forge_runtime::portable::SceString<8, ::sce_forge_runtime::portable::Inline>;",
        "pub type ProbeText16 = ::sce_forge_runtime::portable::SceString<16, ::sce_forge_runtime::portable::Inline>;",
        "pub type ProbeBytes4 = ::sce_forge_runtime::portable::SceBytes<4, ::sce_forge_runtime::portable::Inline>;",
        "fn tag(&mut self, world: &mut W, name: &ProbeText8, frame: &ProbeBytes4) -> ProbeText16;",
        "fn tag(&mut self, name: &ProbeText8, frame: &ProbeBytes4) -> Result<ProbeText16, ProbeFault>;",
        "pub note: ProbeText8,",
        "note: ProbeText8::new(),",
        "if !((name.as_bytes().len() as i128) > 0i128) {",
    ] {
        assert!(unit.contains(expected), "the unit lacks `{expected}`:\n{unit}");
    }
    let header = probe(operation, Language::C11).unwrap_or_else(|why| panic!("{why}"));
    for expected in [
        "} sce_static_string_8_t;",
        "} sce_static_string_16_t;",
        "sce_static_string_16_t probe_tag(probe_t *self, probe_world_t *world, \
         const sce_static_string_8_t *name, const sce_static_bytes_4_t *frame);",
        "sce_static_string_8_t note;",
        ".note = { { 0 } }",
    ] {
        assert!(
            header.contains(expected),
            "the header lacks `{expected}`:\n{header}"
        );
    }
}

/// A caller checks each clause that reads only the operation's parameters and
/// its result, before the body runs for a precondition and after for a
/// postcondition, and the time the call took; a clause over the abstract state
/// is the body's proof's, and is not checked at the call.
#[test]
fn a_call_checks_the_clauses_over_its_parameters_and_result() {
    let operation = r#"  <sce:state>
    <sce:field name="held" type="uint16" initial="0"/>
  </sce:state>
  <sce:operation name="reserve" result="uint16">
    <sce:param name="wanted" type="uint16"/>
    <sce:returns within="500us"/>
    <sce:require cond="wanted &gt; 0"/>
    <sce:modifies field="held"/>
    <sce:ensure cond="result &lt;= wanted"/>
    <sce:ensure cond="held === old(held) + result"/>
  </sce:operation>"#;
    let source = probe(operation, Language::Rust).unwrap_or_else(|why| panic!("{why}"));
    for expected in [
        "pub trait ProbeCalls: sce_sealed::Sealed {",
        "fn reserve(&mut self, wanted: u16) -> Result<u16, ProbeFault>;",
        "if !((wanted as i128) > 0i128) {",
        "clause: \"requires wanted > 0\",",
        "if sce_took > 500 {",
        "if !((result as i128) <= (wanted as i128)) {",
        "clause: \"ensures result <= wanted\",",
        "impl<T, W, C> ProbeCalls for ProbeCaller<T, W, C>",
    ] {
        assert!(
            source.contains(expected),
            "the caller lacks `{expected}`:\n{source}"
        );
    }
    assert!(
        !source.contains("ensures held"),
        "a clause over the abstract state is checked at the call:\n{source}"
    );
}

/// A clause that reads the abstract state or the world only inside `old`
/// reads them still, so the caller leaves it to the body's proof as it leaves
/// a clause that reads them after the call, and checks the clause beside it
/// that reads only the result. Red if the caller asks only what a clause names
/// outside `old`: the unit is then refused, the caller
/// holding no field to read `old(held)` from. The world call reads the world
/// state's field by its name, as a world call's contract does; the operation
/// reads it as `world.sent`.
#[test]
fn a_clause_that_reads_a_field_inside_old_is_not_checked_at_the_call() {
    let operation = r#"  <sce:world>
    <sce:world-state>
      <sce:field name="sent" type="uint8" initial="0"/>
    </sce:world-state>
    <sce:call name="transmit" result="uint8">
      <sce:modifies field="sent"/>
      <sce:ensure cond="result === sent"/>
    </sce:call>
  </sce:world>
  <sce:state>
    <sce:field name="held" type="uint16" initial="0"/>
  </sce:state>
  <sce:operation name="count" result="uint16">
    <sce:ensure cond="result &lt;= 9"/>
    <sce:ensure cond="result === old(held)"/>
    <sce:ensure cond="result &gt;= old(world.sent)"/>
  </sce:operation>"#;
    let source = probe(operation, Language::Rust).unwrap_or_else(|why| panic!("{why}"));
    for expected in [
        "fn count(&mut self) -> Result<u16, ProbeFault>;",
        "if !((result as i128) <= 9i128) {",
        "clause: \"ensures result <= 9\",",
    ] {
        assert!(
            source.contains(expected),
            "the caller lacks `{expected}`:\n{source}"
        );
    }
    for unchecked in [
        "clause: \"ensures result === old(held)\",",
        "clause: \"ensures result >= old(world.sent)\",",
    ] {
        assert!(
            !source.contains(unchecked),
            "a clause over the abstract state or the world is checked at the call:\n{source}"
        );
    }
}

/// Every operation is a call a machine makes, one of no result among them: an
/// operation's parameters and result are values, since a handle stands only
/// in a world call's, and an operation over one is refused where it is read.
/// Red if the checked calls leave an operation out, or if a handle is read as
/// a parameter of an operation.
#[test]
fn every_operation_is_a_call_and_a_handle_stands_in_none() {
    let operations = r#"  <sce:world>
    <sce:handle name="frame_buffer"/>
  </sce:world>
  <sce:operation name="give_back">
    <sce:param name="count" type="uint8"/>
  </sce:operation>
  <sce:operation name="count" result="uint8"/>"#;
    let source = probe(operations, Language::Rust).unwrap_or_else(|why| panic!("{why}"));
    let calls = source
        .split("pub trait ProbeCalls")
        .nth(1)
        .and_then(|rest| rest.split("\n}\n").next())
        .unwrap_or_else(|| panic!("no checked calls:\n{source}"));
    for call in [
        "fn give_back(&mut self, count: u8) -> Result<(), ProbeFault>;",
        "fn count(&mut self) -> Result<u8, ProbeFault>;",
    ] {
        assert!(
            calls.contains(call),
            "the operation is a call, `{call}`:\n{calls}"
        );
    }
    let over_a_handle = r#"  <sce:world>
    <sce:handle name="frame_buffer"/>
  </sce:world>
  <sce:operation name="give_back">
    <sce:param name="buffer" type="handle:frame_buffer"/>
  </sce:operation>"#;
    let refused = refusal(over_a_handle, Language::Rust);
    assert!(
        refused.contains("`handle:frame_buffer` is no type a seam takes here"),
        "the handle is refused as a type of the operation:\n{refused}"
    );
}

/// The fixture of a seam written above another: the standard library's
/// `link_tx` below it, imported as `link`.
fn transport() -> PathBuf {
    fixture_dir().join("transport.scxml")
}

/// The unit `language` generates from `transport`, or the refusal: the unit
/// of the seam above, whatever else the lane writes beside it.
fn transport_unit(language: Language, extension: &str) -> Result<String, String> {
    let content = std::fs::read_to_string(transport()).expect("read transport");
    let output = compile_forge_with_imports(
        &content,
        DocumentLabel::symmetric("transport"),
        language,
        &fixture_dir(),
        &ForgeCompileOptions::default(),
    )
    .map_err(|e| e.error.to_string())?;
    let name = format!("transport.{extension}");
    Ok(output
        .files
        .into_iter()
        .find(|(file, _)| *file == name)
        .unwrap_or_else(|| panic!("no {name} among what transport generates"))
        .1)
}

/// A seam above another holds the checked caller of each seam below in its
/// world (docs/adr/0170, the amendment for the first seam written above
/// another, item 2): `<Seam>World` answers it by the import's alias, as
/// `&mut dyn <Below>Calls`, and the operations below are no operations of
/// the seam above.
#[test]
fn a_seam_above_another_holds_the_checked_caller_of_the_seam_below() {
    let unit = transport_unit(Language::Rust, "rs").expect("transport generates its Rust unit");
    for line in [
        "pub trait TransportWorld {",
        "    fn link(&mut self) -> &mut dyn super::link_tx::LinkTxCalls;",
        "pub trait Transport<W: TransportWorld>: Sized {",
        "    fn start(&mut self, world: &mut W);",
        "    fn send(&mut self, world: &mut W, frame: &TransportBytesFrameMax) -> tx_result::TxResult;",
        "pub struct TransportState {",
        "    pub ready: bool,",
    ] {
        assert!(unit.contains(line), "missing `{line}` in:\n{unit}");
    }
    assert!(
        !unit.contains("fn tx("),
        "the operation below is a world call, no operation above:\n{unit}"
    );
}

/// C11 has no checked call yet, so a seam above another, whose world holds the
/// checked caller of the seam below, is refused there by name.
#[test]
fn c11_refuses_a_seam_above_another_by_name() {
    let why = transport_unit(Language::C11, "h").expect_err("C11 has no checked caller to hold");
    assert!(
        why.contains("seam 'transport'")
            && why.contains("the seam below imported as `link`")
            && why.contains("a seam above another is generated for Rust"),
        "{why}"
    );
}

/// The unit `language` generates from link_tx where the deployment gives
/// `frame_max` the number `frame_max`.
fn link_tx_unit_at(frame_max: u32, language: Language) -> String {
    let _limits = sce_build::limits::scope(
        &sce_build::limits::Limits::parse([format!("frame_max={frame_max}")]).expect("a limit"),
    );
    let content = std::fs::read_to_string(link_tx()).expect("read link_tx");
    let base_dir = link_tx().parent().expect("a directory").to_path_buf();
    generate(&content, "link_tx", language, &base_dir)
        .unwrap_or_else(|why| panic!("link_tx ({language:?}) is refused: {why}"))
        .1
}

/// A byte string whose bound the document names is a type named by the limit
/// (docs/adr/0170, the amendment for the first seam written above another,
/// item 4): where the deployment gives `frame_max` 2048, link_tx's frame is
/// still `LinkTxBytesFrameMax` in Rust and `link_tx_bytes_frame_max_t` in C11,
/// now of 2048 bytes, so a body and a world that name it compile unchanged.
/// Turns red if the alias is named by its number again.
#[test]
fn a_named_bound_names_the_type_at_every_number_the_deployment_gives() {
    let rust = link_tx_unit_at(2048, Language::Rust);
    for line in [
        "pub type LinkTxBytesFrameMax = ::sce_forge_runtime::portable::SceBytes<2048, ::sce_forge_runtime::portable::Inline>;",
        "    fn transmit(&mut self, bytes: &LinkTxBytesFrameMax) -> tx_result::TxResult;",
        "    fn tx(&mut self, world: &mut W, frame: &LinkTxBytesFrameMax) -> tx_result::TxResult;",
    ] {
        assert!(rust.contains(line), "missing `{line}` in:\n{rust}");
    }
    assert!(
        !rust.contains("LinkTxBytes2048") && !rust.contains("LinkTxBytes64"),
        "a type named by its number:\n{rust}"
    );
    let c11 = link_tx_unit_at(2048, Language::C11);
    for line in [
        "} sce_static_bytes_2048_t;",
        "typedef sce_static_bytes_2048_t link_tx_bytes_frame_max_t;",
        "static inline link_tx_bytes_frame_max_t link_tx_bytes_frame_max_of(sce_forge_bytes_view_t bytes) {",
        "    return sce_static_bytes_2048_of(bytes);",
        "TxResult_t link_tx_world_transmit(link_tx_world_t *world, const link_tx_bytes_frame_max_t *bytes);",
    ] {
        assert!(c11.contains(line), "missing `{line}` in:\n{c11}");
    }
}

/// A bound written as a number keeps the type of its number, `<Seam>Bytes<N>`
/// and the buffer every C11 unit shares, beside a named bound of the same
/// number, which is a type of its own over the same buffer: C11 declares the
/// buffer once. Turns red if a named bound and a numbered one of one number
/// are taken for one type, or the buffer is declared once per bound.
#[test]
fn a_numbered_bound_and_a_named_one_of_one_number_are_two_names_of_one_buffer() {
    let body = r#"  <sce:operation name="put" result="enum:tx_result">
    <sce:param name="head" type="bytes[16]"/>
    <sce:param name="frame" type="bytes[frame_max=16]"/>
  </sce:operation>"#;
    let rust = probe(body, Language::Rust).expect("probe generates its Rust unit");
    for line in [
        "pub type ProbeBytes16 = ::sce_forge_runtime::portable::SceBytes<16, ::sce_forge_runtime::portable::Inline>;",
        "pub type ProbeBytesFrameMax = ::sce_forge_runtime::portable::SceBytes<16, ::sce_forge_runtime::portable::Inline>;",
        "    fn put(&mut self, world: &mut W, head: &ProbeBytes16, frame: &ProbeBytesFrameMax) \
         -> tx_result::TxResult;",
    ] {
        assert!(rust.contains(line), "missing `{line}` in:\n{rust}");
    }
    let c11 = probe(body, Language::C11).expect("probe generates its C11 header");
    assert_eq!(
        c11.matches("#define SCE_STATIC_BYTES_16\n").count(),
        1,
        "one buffer of 16 bytes:\n{c11}"
    );
    for line in [
        "typedef sce_static_bytes_16_t probe_bytes_frame_max_t;",
        "TxResult_t probe_put(probe_t *self, probe_world_t *world, \
         const sce_static_bytes_16_t *head, const probe_bytes_frame_max_t *frame);",
    ] {
        assert!(c11.contains(line), "missing `{line}` in:\n{c11}");
    }
}

/// A record an operation answers (docs/adr/0170, D1, "a record of both"; the
/// amendment in order step 5) is the payload type its event schema's unit
/// declares, brought in by the import's line beside the enumerations', in Rust
/// and in C11, and the checked caller reads a clause over it field by field.
/// Turns red if the parser refuses a record at an operation's result
/// (`Slot::OperationResult` in `forge::parser::seam::read_type`), if a unit
/// spells it other than as its schema's payload (`record_type` in
/// `seam_interface`), if the record's line is left out (`type_lines`), or if
/// `result.count` is not read as the field of the record (`Translator::term`).
#[test]
fn a_record_an_operation_answers_is_its_schema_s_payload_in_both_languages() {
    let body = r#"  <sce:import kind="event-schema" src="answer.scxml" as="answer"/>
  <sce:state>
    <sce:field name="count" type="uint32" initial="0"/>
  </sce:state>
  <sce:operation name="tally" result="record:answer">
    <sce:modifies field="count"/>
    <sce:ensure cond="result.count &lt;= 9"/>
    <sce:ensure cond="result.outcome === tx_result.sent ? count === old(count) + 1 : count === old(count)"/>
  </sce:operation>"#;
    let rust = probe(body, Language::Rust).unwrap_or_else(|why| panic!("{why}"));
    for line in [
        "use super::answer;",
        "fn tally(&mut self, world: &mut W) -> answer::AnswerPayload;",
        "fn tally(&mut self) -> Result<answer::AnswerPayload, ProbeFault>;",
        "if !((result.count as i128) <= 9i128) {",
        "clause: \"ensures result.count <= 9\",",
    ] {
        assert!(rust.contains(line), "missing `{line}` in:\n{rust}");
    }
    assert!(
        !rust.contains("clause: \"ensures result.outcome"),
        "a clause over the abstract state is checked at the call:\n{rust}"
    );
    let c11 = probe(body, Language::C11).unwrap_or_else(|why| panic!("{why}"));
    for line in [
        "#include \"answer.h\"",
        "AnswerPayload_t probe_tally(probe_t *self, probe_world_t *world);",
    ] {
        assert!(c11.contains(line), "missing `{line}` in:\n{c11}");
    }
}
