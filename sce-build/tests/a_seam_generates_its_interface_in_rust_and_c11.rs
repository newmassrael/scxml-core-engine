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
//! - The checked caller of each unit (docs/adr/0170, the amendment of order
//!   step 6, items 5 and 7, and the amendment for a C11 machine that calls a
//!   seam) checks the clauses that read only an operation's parameters and
//!   result, and the time it returns within, and leaves the clauses over the
//!   abstract state or the world to the body's proof. Every operation is a
//!   call, since a handle stands in no operation. The two units check the same
//!   clauses and name each alike in a breach; the C11 caller reads a clause
//!   through the functions of `sce/seam_call.h`, which give every operation C
//!   leaves undefined a value or a breach.
//! - The C11 unit declares an entry over each checked call a statechart can
//!   make (docs/adr/0170, the amendment for a C++ machine that calls a seam):
//!   a function of external linkage whose parameters are types C and C++ spell
//!   alike, defined under the seam's own macro.
//! - A seam above another (the fixture `transport`, over `link_tx`) holds
//!   the checked caller of the seam below in its world, by the import's alias,
//!   and C11, whose world does not answer that caller, refuses it by name.
//! - A record an operation answers (the fixture `answer`, docs/adr/0170, the
//!   amendment in order step 5) is the payload of its event schema, brought
//!   in by its import's line, and the caller reads it field by field.
//! - A value that may be absent and a list of a count (the fixture `inquiry`,
//!   docs/adr/0170, the amendment for a value that may be absent) are an
//!   `Option` and the runtime's bounded list in Rust and a struct of each in
//!   C11, a text or a byte string that may be absent lent by reference and by
//!   a pointer; the C11 caller reads each as it runs, within the count and the
//!   places a list has, and refuses by name the one comparison it has no
//!   expression for, of two lists of byte strings or of texts.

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
        // An empty text is the zeroed bytes the initial state starts from.
        "    probe_state_t state;\n    memset(&state, 0, sizeof(state));\n    return state;\n}",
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

/// The clauses a unit's checked caller names in a breach, in the order it
/// checks them, each as the unit spells it: the `clause` of a Rust
/// `Fault::Contract`, and the last argument of a C11 `sce_seam_contract_fault`.
fn breach_clauses(unit: &str) -> Vec<String> {
    unit.lines()
        .filter_map(|line| {
            let line = line.trim();
            line.strip_prefix("clause: ")
                .and_then(|rest| rest.strip_suffix(','))
                .or_else(|| {
                    line.strip_prefix("return sce_seam_contract_fault(")
                        .and_then(|rest| rest.strip_suffix(");"))
                        .and_then(|rest| rest.splitn(4, ", ").nth(3))
                })
        })
        .filter(|clause| clause.starts_with('"'))
        .map(str::to_string)
        .collect()
}

/// The C11 unit's checked caller (docs/adr/0170, the amendment for a C11
/// machine that calls a seam) is the Rust caller's in C11: it checks the
/// preconditions over the parameters before the body runs, times the call by
/// the deployment's clock against the operation's `<sce:returns within>`
/// before it reads a postcondition, checks the postconditions over the
/// parameters and the result, and hands the result back only when all held.
/// Red if `c_caller_items` leaves a clause out, reads one in the harness's
/// C11 (`__int128`, no flag), if the template judges the postconditions before
/// the time, or if the function is named or typed otherwise.
#[test]
fn a_c11_call_checks_the_clauses_over_its_parameters_and_result() {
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
    let source = probe(operation, Language::C11).unwrap_or_else(|why| panic!("{why}"));
    let lines = [
        "#include \"sce/seam_call.h\"",
        "#ifdef SCE_SEAM_CHECKED_CALLS",
        "typedef struct probe_caller {",
        "    probe_t *body;",
        "    probe_world_t *world;",
        "    sce_seam_clock_fn clock;",
        "} probe_caller_t;",
        "static inline bool probe_call_reserve(probe_caller_t *sce_seam_caller, uint16_t wanted, \
         uint16_t *sce_seam_result, sce_seam_fault_t *sce_seam_fault) {",
        "    bool sce_seam_defined = true;",
        "    if (!(((sce_seam_int_t)(wanted)) > ((sce_seam_int_t)0ULL)) || !sce_seam_defined) {",
        "        return sce_seam_contract_fault(sce_seam_fault, \"probe\", \"reserve\", \
         \"requires wanted > 0\");",
        "    const uint64_t sce_seam_started = sce_seam_caller->clock(sce_seam_caller->clock_data);",
        "    const uint16_t result = probe_reserve(sce_seam_caller->body, sce_seam_caller->world, \
         wanted);",
        "    if (sce_seam_took > UINT64_C(500)) {",
        "        return sce_seam_timeout_fault(sce_seam_fault, \"probe\", \"reserve\", \
         UINT64_C(500), sce_seam_took);",
        "    if (!(((sce_seam_int_t)(result)) <= ((sce_seam_int_t)(wanted))) || !sce_seam_defined) {",
        "        return sce_seam_contract_fault(sce_seam_fault, \"probe\", \"reserve\", \
         \"ensures result <= wanted\");",
        "    *sce_seam_result = result;",
        "#endif  /* SCE_SEAM_CHECKED_CALLS */",
    ];
    let mut from = 0;
    for expected in lines {
        let Some(at) = source[from..].find(expected) else {
            panic!("the caller lacks `{expected}` after what precedes it:\n{source}");
        };
        from += at + expected.len();
    }
    assert!(
        !source.contains("ensures held") && !source.contains("__int128"),
        "a clause over the abstract state is checked at the call, or one is read as the \
         harness reads it:\n{source}"
    );
}

/// The two lanes check the same clauses of one document, in the same order,
/// and name each alike in a breach, since both lower the clauses
/// `checked_calls` answers. Red if either lane decides for itself which clause
/// a call checks, or words a breach otherwise.
#[test]
fn the_two_lanes_check_the_same_clauses_and_name_them_alike() {
    let operations = r#"  <sce:world>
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
  <sce:operation name="span" result="uint16">
    <sce:param name="low" type="uint16"/>
    <sce:param name="high" type="uint16"/>
    <sce:require cond="low &lt;= high"/>
    <sce:require cond="held &lt;= high"/>
    <sce:ensure cond="result === high - low"/>
    <sce:ensure cond="result &gt;= old(world.sent)"/>
    <sce:ensure cond="result &lt;= high"/>
  </sce:operation>
  <sce:operation name="mark">
    <sce:param name="on" type="bool"/>
    <sce:require cond="on"/>
  </sce:operation>"#;
    let rust = probe(operations, Language::Rust).unwrap_or_else(|why| panic!("{why}"));
    let c11 = probe(operations, Language::C11).unwrap_or_else(|why| panic!("{why}"));
    let named = breach_clauses(&rust);
    assert_eq!(
        named,
        [
            "\"requires low <= high\"",
            "\"ensures result === high - low\"",
            "\"ensures result <= high\"",
            "\"requires on\"",
        ],
        "the Rust caller checks other clauses:\n{rust}"
    );
    assert_eq!(
        breach_clauses(&c11),
        named,
        "the C11 caller checks other clauses than the Rust caller, or names one otherwise:\n{c11}"
    );
}

/// A clause read at a call in C11 has a value where C gives its operations
/// one, and is a breach where it does not: an integer is read in the 128 bits
/// of `sce/seam_call.h`, and a sum, a difference, a product, a quotient, a
/// remainder and a negation are each the function of that header that clears
/// the flag where the operation overflows or divides by zero. Red if the
/// caller writes C's own operator, whose overflow and whose division by zero
/// are undefined behaviour in the machine that makes the call.
#[test]
fn a_c11_call_reads_arithmetic_through_the_functions_that_define_it() {
    let operation = r#"  <sce:operation name="mix" result="int32">
    <sce:param name="a" type="int32"/>
    <sce:param name="b" type="int32"/>
    <sce:ensure cond="result === a + b"/>
    <sce:ensure cond="result === a - b"/>
    <sce:ensure cond="result === a * b"/>
    <sce:ensure cond="result === a / b"/>
    <sce:ensure cond="result === a % b"/>
    <sce:ensure cond="result === -a"/>
  </sce:operation>"#;
    let source = probe(operation, Language::C11).unwrap_or_else(|why| panic!("{why}"));
    let a = "((sce_seam_int_t)(a))";
    let b = "((sce_seam_int_t)(b))";
    for (function, operands) in [
        ("sce_seam_add", format!("{a}, {b}")),
        ("sce_seam_sub", format!("{a}, {b}")),
        ("sce_seam_mul", format!("{a}, {b}")),
        ("sce_seam_div", format!("{a}, {b}")),
        ("sce_seam_rem", format!("{a}, {b}")),
        ("sce_seam_neg", a.to_string()),
    ] {
        let expected = format!(
            "    if (!(((sce_seam_int_t)(result)) == {function}({operands}, &sce_seam_defined)) || \
             !sce_seam_defined) {{"
        );
        assert!(
            source.contains(&expected),
            "the caller lacks `{expected}`:\n{source}"
        );
    }
}

/// A byte string and a text are passed to a C11 call by a pointer to the
/// caller's, as the operation's own function takes them, and a clause reads
/// each through the pointer as its bytes: a text as the bytes before its
/// terminator and no further than its bound, a byte string no further than its
/// buffer, a part of one through the function that refuses a part outside it,
/// and two of them compared by their bytes. Red if a clause reads a parameter
/// as a value where it is a pointer, reads a byte string's length unbounded,
/// or compares two byte strings by `==`, which C does not define of a struct.
#[test]
fn a_c11_call_reads_a_text_and_a_byte_string_through_the_caller_s_pointer() {
    let operation = r#"  <sce:operation name="title" result="string[16]">
    <sce:param name="name" type="string[8]"/>
    <sce:param name="code" type="bytes[4]"/>
    <sce:require cond="len(name) &gt; 0"/>
    <sce:require cond="slice(code, 0, 1) === slice(code, 0, 1)"/>
    <sce:ensure cond="len(result) &gt;= len(name)"/>
  </sce:operation>"#;
    let source = probe(operation, Language::C11).unwrap_or_else(|why| panic!("{why}"));
    let name = "sce_seam_text(((*name)).data, sizeof (((*name)).data) - 1u)";
    let code = "sce_seam_bytes(((*code)).data, ((*code)).len, sizeof (((*code)).data))";
    let part = format!(
        "sce_seam_slice({code}, ((sce_seam_int_t)0ULL), ((sce_seam_int_t)1ULL), &sce_seam_defined)"
    );
    for expected in [
        "static inline bool probe_call_title(probe_caller_t *sce_seam_caller, const \
         sce_static_string_8_t *name, const sce_static_bytes_4_t *code, sce_static_string_16_t \
         *sce_seam_result, sce_seam_fault_t *sce_seam_fault) {"
            .to_string(),
        format!("    if (!(((sce_seam_int_t)({name}).len) > ((sce_seam_int_t)0ULL)) || !sce_seam_defined) {{"),
        format!("    if (!sce_seam_same_bytes({part}, {part}) || !sce_seam_defined) {{"),
        "    const sce_static_string_16_t result = probe_title(sce_seam_caller->body, \
         sce_seam_caller->world, name, code);"
            .to_string(),
        format!(
            "    if (!(((sce_seam_int_t)(sce_seam_text((result).data, sizeof ((result).data) - \
             1u)).len) >= ((sce_seam_int_t)({name}).len)) || !sce_seam_defined) {{"
        ),
    ] {
        assert!(
            source.contains(&expected),
            "the caller lacks `{expected}`:\n{source}"
        );
    }
}

/// An operation that declares no clause a call checks and no time to return
/// within is still a call, which never answers a breach: its function reads no
/// flag and no clock, and says that it leaves the fault unread, so a compiler
/// that reports an unused parameter reports none. An operation of no result
/// has no place to answer one in. Red if the function declares a flag or reads
/// the clock it has no use for, or leaves `sce_seam_fault` unused.
#[test]
fn a_c11_call_of_no_clause_and_no_time_never_answers_a_breach() {
    let operation = r#"  <sce:state>
    <sce:field name="open" type="bool" initial="true"/>
  </sce:state>
  <sce:operation name="close">
    <sce:modifies field="open"/>
    <sce:ensure cond="!open"/>
  </sce:operation>"#;
    let source = probe(operation, Language::C11).unwrap_or_else(|why| panic!("{why}"));
    let function = "static inline bool probe_call_close(probe_caller_t *sce_seam_caller, \
                    sce_seam_fault_t *sce_seam_fault) {\n    (void)sce_seam_fault;\n    \
                    probe_close(sce_seam_caller->body, sce_seam_caller->world);\n    return \
                    true;\n}";
    assert!(
        source.contains(function),
        "the caller lacks `{function}`:\n{source}"
    );
}

/// A parameter of the document that the checked call's function would spell
/// as a name the function holds for itself is refused by name in C11, and
/// taken in Rust, whose caller holds other names; and an operation whose own
/// function is spelled as the checked call of another is refused where the
/// two meet. Red if the function shadows its own caller, reads the document's
/// parameter where it means its own local, or the header defines one name
/// twice.
#[test]
fn a_name_the_c11_call_takes_is_refused_where_the_document_s_meets_it() {
    let twins = r#"  <sce:operation name="call_tx"/>
  <sce:operation name="tx"/>"#;
    let why = refusal(twins, Language::C11);
    assert!(
        why.contains(
            "the operation `call_tx` and the checked call of the operation `tx` are both \
             `probe_call_tx` in C11"
        ),
        "{why}"
    );
    probe(twins, Language::Rust).unwrap_or_else(|why| panic!("Rust refuses them: {why}"));

    let operation = r#"  <sce:operation name="aim">
    <sce:param name="sce_seam_fault" type="uint8"/>
  </sce:operation>"#;
    let why = refusal(operation, Language::C11);
    assert!(
        why.contains("seam 'probe'")
            && why.contains(
                "the place a breach is answered in and the parameter `sce_seam_fault` of the \
                 operation `aim` are both `sce_seam_fault` in C11"
            ),
        "{why}"
    );
    probe(operation, Language::Rust).unwrap_or_else(|why| panic!("Rust refuses it: {why}"));
}

/// The lines of `expected` stand in `source` in that order, each after the
/// one before it.
fn holds_in_order(source: &str, expected: &[&str]) {
    let mut from = 0;
    for line in expected {
        let Some(at) = source[from..].find(line) else {
            panic!("the header lacks `{line}` after what precedes it:\n{source}");
        };
        from += at + line.len();
    }
}

/// The C11 header declares, over each checked call, an entry a C++ machine
/// calls the seam through (docs/adr/0170, the amendment for a C++ machine that
/// calls a seam): a function of external linkage whose every parameter is a
/// type C and C++ spell alike, declared with the checked caller and defined
/// under the seam's own macro. A text is taken as its characters and a byte
/// string as its bytes and their count, each held in the seam's own type and
/// lent to the checked call; the answer is cleared before the call and handed
/// back through the buffer the caller gave; a breach is answered as its kind,
/// with its clause and its times. Where no checked call is compiled, a source
/// that asks for the entries stops its compilation by name. Red if the entry is
/// defined wherever the header is included (two sources of one program would
/// define it twice), if it names a type of the header in its prototype, if it
/// passes the caller's pointers on unheld, if it answers before it has judged
/// the call, or if a compiler with no 128-bit integer is left to find the
/// entries missing where the program links.
#[test]
fn a_c11_header_declares_an_entry_over_each_checked_call() {
    let operation = r#"  <sce:operation name="title" result="string[16]">
    <sce:param name="name" type="string[8]"/>
    <sce:param name="code" type="bytes[4]"/>
    <sce:require cond="len(name) &gt; 0"/>
  </sce:operation>"#;
    let source = probe(operation, Language::C11).unwrap_or_else(|why| panic!("{why}"));
    let prototype =
        "int probe_enter_title(struct probe_caller *sce_seam_caller, const char *name, \
                     const uint8_t *code, size_t sce_seam_len_code, char *sce_seam_out, size_t \
                     sce_seam_outcap, const char **sce_seam_clause, uint64_t *sce_seam_within_us, \
                     uint64_t *sce_seam_took_us)";
    let declared = format!("{prototype};");
    let defined = format!("{prototype} {{");
    holds_in_order(
        &source,
        &[
            "} probe_caller_t;",
            "static inline bool probe_call_title(",
            declared.as_str(),
            "#ifdef PROBE_SEAM_ENTRIES",
            defined.as_str(),
            "    sce_seam_fault_t sce_seam_fault = { SCE_SEAM_FAULT_NONE, NULL, NULL, NULL, 0u, 0u };",
            "    const sce_static_string_8_t sce_seam_held_name = sce_static_string_8_of(name);",
            "    const sce_forge_bytes_view_t sce_seam_view_code = { code, sce_seam_len_code };",
            "    const sce_static_bytes_4_t sce_seam_held_code = \
             sce_static_bytes_4_of(sce_seam_view_code);",
            "    sce_static_string_16_t sce_seam_answer;",
            "    sce_seam_clear(&sce_seam_answer, sizeof(sce_seam_answer));",
            "    if (!probe_call_title(sce_seam_caller, &sce_seam_held_name, &sce_seam_held_code, \
             &sce_seam_answer, &sce_seam_fault)) {",
            "        *sce_seam_clause = sce_seam_fault.clause;",
            "        *sce_seam_within_us = sce_seam_fault.within_us;",
            "        *sce_seam_took_us = sce_seam_fault.took_us;",
            "        return (int)sce_seam_fault.kind;",
            "    }",
            "    sce_seam_copy_text(sce_seam_out, sce_seam_outcap, sce_seam_answer.data, \
             sizeof(sce_seam_answer.data) - 1u);",
            "    return (int)SCE_SEAM_FAULT_NONE;",
            "#endif  /* PROBE_SEAM_ENTRIES */",
            "#else  /* SCE_SEAM_CHECKED_CALLS */",
            "#ifdef PROBE_SEAM_ENTRIES",
            "#error \"PROBE_SEAM_ENTRIES asks for the entries of the seam probe, and \
             sce/seam_call.h checks a call only where the compiler has a 128-bit integer\"",
            "#endif",
            "#endif  /* SCE_SEAM_CHECKED_CALLS */",
        ],
    );
    assert_eq!(
        source.matches(prototype).count(),
        2,
        "the entry is declared once and defined once:\n{source}"
    );
}

/// An entry carries a value of an enumeration as the number its document
/// declares for it, a byte string it answers with the length the body gave,
/// and a record field by field, in the order its schema declares them; an
/// operation of no result answers through no place, and one over a fixed
/// array, which no statechart holds a value of, has no entry. Red if a record
/// crosses as the struct of its schema's C header, which a C++ machine cannot
/// read; if an enumeration crosses in its C type; if a byte string's length is
/// cut to what was copied, so a caller cannot tell an answer its type does not
/// hold; or if an entry is written over a type it cannot carry.
#[test]
fn an_entry_carries_each_value_in_a_type_c_and_cpp_spell_alike() {
    let body = r#"  <sce:import kind="event-schema" src="answer.scxml" as="answer"/>
  <sce:operation name="tally" result="record:answer"/>
  <sce:operation name="note">
    <sce:param name="last" type="enum:tx_result"/>
    <sce:param name="sure" type="bool"/>
  </sce:operation>
  <sce:operation name="scan" result="bytes[4]">
    <sce:param name="count" type="uint16"/>
  </sce:operation>
  <sce:operation name="level" result="uint8">
    <sce:param name="levels" type="list&lt;uint8&gt;[4..4]"/>
  </sce:operation>"#;
    let source = probe(body, Language::C11).unwrap_or_else(|why| panic!("{why}"));
    let tail = "const char **sce_seam_clause, uint64_t *sce_seam_within_us, uint64_t \
                *sce_seam_took_us)";
    for expected in [
        format!(
            "int probe_enter_tally(struct probe_caller *sce_seam_caller, uint64_t \
             *sce_seam_out_outcome, uint32_t *sce_seam_out_count, {tail};"
        ),
        "    AnswerPayload_t sce_seam_answer;".to_string(),
        "    *sce_seam_out_outcome = (uint64_t)sce_seam_answer.outcome;".to_string(),
        "    *sce_seam_out_count = sce_seam_answer.count;".to_string(),
        format!(
            "int probe_enter_note(struct probe_caller *sce_seam_caller, uint64_t last, bool sure, \
             {tail};"
        ),
        "    if (!probe_call_note(sce_seam_caller, (TxResult_t)last, sure, &sce_seam_fault)) {"
            .to_string(),
        format!(
            "int probe_enter_scan(struct probe_caller *sce_seam_caller, uint16_t count, uint8_t \
             *sce_seam_out, size_t sce_seam_outcap, size_t *sce_seam_outlen, {tail};"
        ),
        "    *sce_seam_outlen = sce_seam_copy_bytes(sce_seam_out, sce_seam_outcap, \
         sce_seam_answer.data, sce_seam_answer.len, sizeof(sce_seam_answer.data));"
            .to_string(),
    ] {
        assert!(
            source.contains(&expected),
            "the entries lack `{expected}`:\n{source}"
        );
    }
    assert!(
        source.contains("static inline bool probe_call_level(")
            && !source.contains("probe_enter_level"),
        "an operation over a fixed array is a checked call and has no entry:\n{source}"
    );
}

/// An entry carries a `bool` or an integer that may be absent as whether it is
/// present and its value, either way, and a text that may be absent where it
/// answers one, as whether it is present and the buffer a text is answered
/// through (docs/adr/0170, the amendment for a value that may be absent): the
/// struct `sce/c/forge/optional.h` gives the value is the header's, and a C++
/// machine names none of it. The entry fills the struct the checked call takes
/// member by member, absent unless the caller said present, and hands the
/// answer back as the flag and the value. A byte string that may be absent
/// crosses either way as the flag beside what a byte string crosses as,
/// filled into the struct where the caller said present (docs/adr/0212, the
/// order of work, step 6). An operation that takes a text that may be absent
/// is a checked call and has no entry. Red if the struct crosses the entry,
/// if a value the caller called absent is passed on as present, if the bytes
/// of one are copied past its buffer, or if an entry is written over a value
/// it cannot carry.
#[test]
fn an_entry_carries_a_value_that_may_be_absent_as_a_flag_and_a_value() {
    let body = r#"  <sce:operation name="peek" result="optional&lt;string[16]&gt;">
    <sce:param name="limit" type="optional&lt;uint32&gt;"/>
  </sce:operation>
  <sce:operation name="due" result="optional&lt;int64&gt;"/>
  <sce:operation name="named" result="uint8">
    <sce:param name="name" type="optional&lt;string[8]&gt;"/>
  </sce:operation>
  <sce:operation name="tagged" result="optional&lt;bytes[4]&gt;"/>
  <sce:operation name="sealed" result="uint8">
    <sce:param name="seal" type="optional&lt;bytes[4]&gt;"/>
  </sce:operation>"#;
    let source = probe(body, Language::C11).unwrap_or_else(|why| panic!("{why}"));
    let tail = "const char **sce_seam_clause, uint64_t *sce_seam_within_us, uint64_t \
                *sce_seam_took_us)";
    let peek = format!(
        "int probe_enter_peek(struct probe_caller *sce_seam_caller, bool sce_seam_has_limit, \
         uint32_t limit, bool *sce_seam_outhas, char *sce_seam_out, size_t sce_seam_outcap, \
         {tail} {{"
    );
    holds_in_order(
        &source,
        &[
            peek.as_str(),
            "    sce_optional_uint32_t sce_seam_held_limit;",
            "    sce_seam_clear(&sce_seam_held_limit, sizeof(sce_seam_held_limit));",
            "    if (sce_seam_has_limit) {",
            "        sce_seam_held_limit.present = true;",
            "        sce_seam_held_limit.value = limit;",
            "    }",
            "    sce_optional_string_16_t sce_seam_answer;",
            "    if (!probe_call_peek(sce_seam_caller, sce_seam_held_limit, &sce_seam_answer, \
             &sce_seam_fault)) {",
            "    *sce_seam_outhas = sce_seam_answer.present; sce_seam_copy_text(sce_seam_out, \
             sce_seam_outcap, sce_seam_answer.value.data, sizeof(sce_seam_answer.value.data) - 1u);",
        ],
    );
    for expected in [
        format!(
            "int probe_enter_due(struct probe_caller *sce_seam_caller, bool *sce_seam_outhas, \
             int64_t *sce_seam_out, {tail};"
        ),
        "    *sce_seam_outhas = sce_seam_answer.present; *sce_seam_out = sce_seam_answer.value;"
            .to_string(),
    ] {
        assert!(
            source.contains(&expected),
            "the entries lack `{expected}`:\n{source}"
        );
    }
    let sealed = format!(
        "int probe_enter_sealed(struct probe_caller *sce_seam_caller, bool sce_seam_has_seal, \
         const uint8_t *seal, size_t sce_seam_len_seal, uint8_t *sce_seam_out, {tail} {{"
    );
    holds_in_order(
        &source,
        &[
            sealed.as_str(),
            "    sce_optional_bytes_4_t sce_seam_held_seal;",
            "    sce_seam_clear(&sce_seam_held_seal, sizeof(sce_seam_held_seal));",
            "    if (sce_seam_has_seal) {",
            "        sce_seam_held_seal.present = true;",
            "        sce_seam_held_seal.value.len = sce_seam_len_seal < \
             sizeof(sce_seam_held_seal.value.data) ? sce_seam_len_seal : \
             sizeof(sce_seam_held_seal.value.data);",
            "        (void)sce_seam_copy_bytes(sce_seam_held_seal.value.data, \
             sizeof(sce_seam_held_seal.value.data), seal, sce_seam_held_seal.value.len, \
             sce_seam_held_seal.value.len);",
            "    }",
            "    if (!probe_call_sealed(sce_seam_caller, &sce_seam_held_seal, &sce_seam_answer, \
             &sce_seam_fault)) {",
        ],
    );
    for expected in [
        format!(
            "int probe_enter_tagged(struct probe_caller *sce_seam_caller, bool *sce_seam_outhas, \
             uint8_t *sce_seam_out, size_t sce_seam_outcap, size_t *sce_seam_outlen, {tail};"
        ),
        "    *sce_seam_outhas = sce_seam_answer.present; *sce_seam_outlen = \
         sce_seam_answer.present ? sce_seam_copy_bytes(sce_seam_out, sce_seam_outcap, \
         sce_seam_answer.value.data, sce_seam_answer.value.len, \
         sizeof(sce_seam_answer.value.data)) : 0u;"
            .to_string(),
    ] {
        assert!(
            source.contains(&expected),
            "the entries lack `{expected}`:\n{source}"
        );
    }
    assert!(
        source.contains("static inline bool probe_call_named(")
            && !source.contains("probe_enter_named"),
        "`named` is a checked call and has no entry:\n{source}"
    );
}

/// An entry carries a list of a count of integers an operation takes as its
/// elements and their count, and one of texts as the characters of each and
/// their count (docs/adr/0170, the amendment for a value that may be absent):
/// the struct the seam's header holds a list in is the header's, and a C++
/// machine names none of it. The entry fills the struct the checked call
/// takes element by element, a text through the function that fills its
/// buffer, no further than the count given or the struct's bound, and lends
/// it. An operation over a list of any other element, or that answers a
/// list, is a checked call and has no entry. Red if the struct crosses the
/// entry, if the entry writes past the bound on a count a caller gave it, if
/// the count it holds is not the count it copied, or if an entry is written
/// over a list it cannot carry.
#[test]
fn an_entry_carries_a_list_of_a_count_as_its_elements_and_their_count() {
    let body = r#"  <sce:operation name="admit" result="uint8">
    <sce:param name="levels" type="list&lt;uint32&gt;[8]"/>
    <sce:param name="labels" type="list&lt;string[16]&gt;[4]"/>
    <sce:param name="slot" type="uint16"/>
  </sce:operation>
  <sce:operation name="flagged" result="uint8">
    <sce:param name="flags" type="list&lt;bool&gt;[4]"/>
  </sce:operation>
  <sce:operation name="known" result="list&lt;uint32&gt;[8]"/>"#;
    let source = probe(body, Language::C11).unwrap_or_else(|why| panic!("{why}"));
    let admit = "int probe_enter_admit(struct probe_caller *sce_seam_caller, const uint32_t \
                 *levels, size_t sce_seam_len_levels, const char *const *labels, size_t \
                 sce_seam_len_labels, uint16_t slot, uint8_t *sce_seam_out, const char \
                 **sce_seam_clause, uint64_t *sce_seam_within_us, uint64_t *sce_seam_took_us)";
    let declared = format!("{admit};");
    let defined = format!("{admit} {{");
    holds_in_order(
        &source,
        &[
            " * A list of a count of integers an operation takes crosses as its elements and",
            declared.as_str(),
            defined.as_str(),
            "    probe_uint32_list_8_t sce_seam_held_levels;",
            "    sce_seam_clear(&sce_seam_held_levels, sizeof(sce_seam_held_levels));",
            "    for (size_t sce_seam_at_levels = 0u; sce_seam_at_levels < sce_seam_len_levels && \
             sce_seam_at_levels < 8u; ++sce_seam_at_levels) {",
            "        sce_seam_held_levels.items[sce_seam_at_levels] = levels[sce_seam_at_levels];",
            "        sce_seam_held_levels.len = sce_seam_at_levels + 1u;",
            "    }",
            "    probe_string_16_list_4_t sce_seam_held_labels;",
            "    sce_seam_clear(&sce_seam_held_labels, sizeof(sce_seam_held_labels));",
            "    for (size_t sce_seam_at_labels = 0u; sce_seam_at_labels < sce_seam_len_labels && \
             sce_seam_at_labels < 4u; ++sce_seam_at_labels) {",
            "        sce_seam_held_labels.items[sce_seam_at_labels] = \
             sce_static_string_16_of(labels[sce_seam_at_labels]);",
            "        sce_seam_held_labels.len = sce_seam_at_labels + 1u;",
            "    }",
            "    uint8_t sce_seam_answer;",
            "    if (!probe_call_admit(sce_seam_caller, &sce_seam_held_levels, \
             &sce_seam_held_labels, slot, &sce_seam_answer, &sce_seam_fault)) {",
            "    *sce_seam_out = sce_seam_answer;",
        ],
    );
    for operation in ["flagged", "known"] {
        assert!(
            source.contains(&format!("static inline bool probe_call_{operation}("))
                && !source.contains(&format!("probe_enter_{operation}")),
            "`{operation}` is a checked call and has no entry:\n{source}"
        );
    }
    let plain = probe(
        r#"  <sce:operation name="count" result="uint8"/>"#,
        Language::C11,
    )
    .unwrap_or_else(|why| panic!("{why}"));
    assert!(
        !plain.contains("A list of a count of integers an operation takes"),
        "a header of no entry over a list says nothing of one:\n{plain}"
    );
}

/// A name an entry takes is refused where the document's meets it, as the
/// checked call's is: an operation whose own function is spelled as the entry
/// of another, and a parameter spelled as a place the entry answers through.
/// Rust, whose unit declares no entry, takes both. Red if the header defines
/// one name twice or an entry reads the document's parameter where it means
/// its own.
#[test]
fn a_name_an_entry_takes_is_refused_where_the_document_s_meets_it() {
    let twins = r#"  <sce:operation name="enter_tx"/>
  <sce:operation name="tx"/>"#;
    let why = refusal(twins, Language::C11);
    assert!(
        why.contains(
            "the operation `enter_tx` and the entry of the operation `tx` are both \
             `probe_enter_tx` in C11"
        ),
        "{why}"
    );
    probe(twins, Language::Rust).unwrap_or_else(|why| panic!("Rust refuses them: {why}"));

    let operation = r#"  <sce:operation name="aim">
    <sce:param name="sce_seam_clause" type="uint8"/>
  </sce:operation>"#;
    let why = refusal(operation, Language::C11);
    assert!(
        why.contains("seam 'probe'")
            && why.contains(
                "the place a broken clause is answered in and the parameter `sce_seam_clause` \
                 of the operation `aim` are both `sce_seam_clause` in C11"
            ),
        "{why}"
    );
    probe(operation, Language::Rust).unwrap_or_else(|why| panic!("Rust refuses it: {why}"));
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

/// The world of a C11 seam does not answer the checked caller of a seam below
/// it, so a seam above another, whose world holds that caller, is refused
/// there by name.
#[test]
fn c11_refuses_a_seam_above_another_by_name() {
    let why = transport_unit(Language::C11, "h").expect_err("a C11 world answers no caller");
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

/// A record whose one text may be absent is held in the storage a record of a
/// text is, since its schema's payload is generic over it either way
/// (docs/adr/0086, section 16.3), and one that holds a JSON object of no schema,
/// in a change of a page alone, on the heap (docs/adr/0163, "Amendment
/// (2026-12-25)", A1): a page is lent from the frame of the call's body. Red if
/// the storage is asked of the fields' own types and not of what each holds
/// (`record_storage` in `seam_interface`), so that the first names no storage and
/// its unit does not compile, or if a page keeps an object in place.
#[test]
fn a_record_is_named_in_the_storage_of_what_its_fields_hold() {
    let work = tempfile::tempdir().expect("tempdir");
    let schema = |name: &str, field: &str| {
        let text = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="{name}" sce:event-name="seam.{name}">
  <datamodel>
    <data id="held" sce:type="{field}" sce:direction="in"/>
    <data id="at" sce:type="int64" sce:direction="in" sce:valid-time="from"/>
  </datamodel>
</scxml>
"#
        );
        std::fs::write(work.path().join(format!("{name}.scxml")), text).expect("write a record");
    };
    schema("noted", "optional&lt;string[8]&gt;");
    schema(
        "extra",
        "optional&lt;json_object[64, depth 2, members 4]&gt;",
    );
    let body = r#"  <sce:import kind="enum" src="sce:std/journal/pull_outcome.scxml" as="pull_outcome"/>
  <sce:import kind="event-schema" src="sce:std/journal/pulled.scxml" as="pulled"/>
  <sce:import kind="event-schema" src="noted.scxml" as="noted"/>
  <sce:import kind="event-schema" src="extra.scxml" as="extra"/>
  <sce:operation name="read" result="record:noted"/>
  <sce:operation name="changes" result="record:pulled" waits="true" pull="true" page="noted extra">
    <sce:param name="cursor" type="bytes[journal_cursor=1024]"/>
    <sce:returns within="5000000us"/>
  </sce:operation>"#;
    let (_, rust) = generate(&seam("probe", body), "probe", Language::Rust, work.path())
        .unwrap_or_else(|why| panic!("{why}"));
    for named in [
        "-> noted::NotedPayload<::sce_forge_runtime::portable::Inline>;",
        "Noted(noted::NotedPayload<::sce_forge_runtime::portable::Inline>)",
        "Extra(extra::ExtraPayload<::sce_forge_runtime::portable::Heap>)",
    ] {
        assert!(rust.contains(named), "missing `{named}` in:\n{rust}");
    }
}

/// The unit `language` generates from the fixture `inquiry`, a seam of a
/// value that may be absent and of a list of a count at every place a seam
/// writes one.
fn inquiry(language: Language) -> String {
    let content =
        std::fs::read_to_string(fixture_dir().join("inquiry.scxml")).expect("read the seam");
    generate(&content, "inquiry", language, &fixture_dir())
        .unwrap_or_else(|why| panic!("inquiry ({language:?}) is refused: {why}"))
        .1
}

/// A value that may be absent and a list of a count (docs/adr/0170, the
/// amendment for a value that may be absent, item 4). Rust holds the first as
/// an `Option` and the second as the runtime's bounded list held in place,
/// taken by reference as a byte string is, and starts each at its literal; the
/// checked caller reads `null`, `.value`, `??`, `len` and an element as the
/// contract writes them, with no parentheses its unit would be warned of. C11
/// holds the first in the struct `sce/c/forge/optional.h` gives every such value
/// and the second in a struct of its elements and their count, named by its
/// element and its bound and taken by a pointer to the caller's. A text or a
/// byte string that may be absent is the `Option` of the seam's type of it,
/// lent by reference and read borrowed, and in C11 the struct over the buffer
/// of its bound, declared under the guard every unit that holds one shares and
/// taken by a pointer.
///
/// Turns red if `RustNames::value` or `CNames::value` in `seam_interface`
/// spells either otherwise, if `by_reference` passes a list of a count or a
/// text that may be absent by value, if `by_pointer` passes the C11 struct of
/// one by value, if `CNames::optional` declares none for a text or a byte
/// string, if `Shape::lent` in `seam_contract` reads one out of its place
/// (the unit then moves out of a borrow and does not compile), if
/// `bounds_of` declares no text for the element of a list, if
/// `RustNames::literal` or `CNames::literal` starts one otherwise, if the C11
/// header leaves out `sce/c/forge/optional.h` or the declaration of an optional
/// enumeration (`render_seam_c11`), or if the translation of `x.value`,
/// `x ?? d` and `xs[i]` in `seam_contract` (`present_value`, `otherwise`,
/// the `Index` arm) writes another term.
#[test]
fn a_value_that_may_be_absent_and_a_list_of_a_count_are_held_in_both_languages() {
    const WANTED: &str = "::sce_forge_runtime::portable::BoundedList<InquiryText8, 2, \
                          ::sce_forge_runtime::portable::Inline>";
    const CODES: &str =
        "::sce_forge_runtime::portable::BoundedList<u16, 4, ::sce_forge_runtime::portable::Inline>";
    const READ: &str = "the value of a value that may be absent is read where it is present";
    const TEXT: &str = "Option<InquiryText8>";
    const SEAL: &str = "Option<InquiryBytes4>";
    let unit = inquiry(Language::Rust);
    for expected in [
        "pub type InquiryText8 = ::sce_forge_runtime::portable::SceString<8, \
         ::sce_forge_runtime::portable::Inline>;"
            .to_string(),
        // The bound of a byte string only a value that may be absent holds.
        "pub type InquiryBytes4 = ::sce_forge_runtime::portable::SceBytes<4, \
         ::sce_forge_runtime::portable::Inline>;"
            .to_string(),
        "/// - `label`, `optional<string[8]>`, initially absent.".to_string(),
        format!("fn note(&mut self, given: &{TEXT}, seal: &{SEAL}) -> {TEXT};"),
        format!(
            "fn tag(&mut self, world: &mut W, given: &{TEXT}, seal: &{SEAL}, \
             fallback: &InquiryText8) -> {TEXT};"
        ),
        format!(
            "fn tag(&mut self, given: &{TEXT}, seal: &{SEAL}, fallback: &InquiryText8) -> \
             Result<{TEXT}, InquiryFault>;"
        ),
        format!(
            "if !(given.is_none() || (((match given.as_ref() {{ Some(sce_v) => \
             sce_v.as_bytes(), None => unreachable!(\"{READ}\") }}).len() as i128) > 0i128)) {{"
        ),
        "if !((given.as_ref().map_or(fallback.as_bytes(), |sce_v| sce_v.as_bytes()).len() \
         as i128) <= 8i128) {"
            .to_string(),
        format!(
            "if !(seal.is_none() || (((match seal.as_ref() {{ Some(sce_v) => \
             sce_v.as_slice(), None => unreachable!(\"{READ}\") }}).len() as i128) == 4i128)) {{"
        ),
        "let result = self.body.tag(&mut self.world, given, seal, fallback);".to_string(),
        format!(
            "if !(result.is_none() || ((result.as_ref().map(|sce_v| sce_v.as_bytes()) == \
             given.as_ref().map(|sce_v| sce_v.as_bytes())) || ((match result.as_ref() {{ \
             Some(sce_v) => sce_v.as_bytes(), None => unreachable!(\"{READ}\") }}) == \
             fallback.as_bytes()))) {{"
        ),
        "/// - `asked`, `optional<uint32>`, initially absent.".to_string(),
        "/// - `classes`, `list<string[8]>[2]`, initially empty.".to_string(),
        "/// - `limit`, `optional<uint8>`, initially `3`.".to_string(),
        "/// - `marks`, `list<uint16>[4]`, initially `1, 2`.".to_string(),
        format!("fn ask(&mut self, age: Option<u32>, wanted: &{WANTED}) -> Option<u16>;"),
        format!(
            "fn begin(&mut self, world: &mut W, age: Option<u32>, wanted: &{WANTED}, \
             codes: &{CODES}) -> Option<u16>;"
        ),
        format!(
            "fn begin(&mut self, age: Option<u32>, wanted: &{WANTED}, codes: &{CODES}) -> \
             Result<Option<u16>, InquiryFault>;"
        ),
        "pub last: Option<tx_result::TxResult>,".to_string(),
        "pub limit: Option<u8>,".to_string(),
        format!("pub marks: {CODES},"),
        "last: None,".to_string(),
        "limit: Some(3),".to_string(),
        format!("marks: <{CODES}>::proven(&[1, 2]),"),
        format!(
            "if !(age.is_none() || ((match age {{ Some(sce_v) => sce_v as i128, \
             None => unreachable!(\"{READ}\") }}) > 0i128)) {{"
        ),
        "clause: \"requires age === null || age.value > 0\",".to_string(),
        "if !(age.map_or(60i128, |sce_v| sce_v as i128) >= 1i128) {".to_string(),
        "if !(((codes.as_slice().len() as i128) > 0i128) && \
         ((codes.as_slice()[(0i128) as usize] as i128) > 0i128)) {"
            .to_string(),
        "let result = self.body.begin(&mut self.world, age, wanted, codes);".to_string(),
        format!(
            "if !(if result.is_some() {{ (match result {{ Some(sce_v) => sce_v as i128, \
             None => unreachable!(\"{READ}\") }}) == \
             (codes.as_slice()[(0i128) as usize] as i128) }} else {{ true }}) {{"
        ),
    ] {
        assert!(
            unit.contains(expected.as_str()),
            "the unit lacks `{expected}`:\n{unit}"
        );
    }
    assert!(
        !unit.contains("clause: \"ensures marks"),
        "a clause over the abstract state is checked at the call:\n{unit}"
    );

    let header = inquiry(Language::C11);
    for expected in [
        "#include \"sce/c/forge/optional.h\"",
        "} sce_static_string_8_t;",
        "typedef TxResult_t tx_result_enum_t;",
        "SCE_OPTIONAL_DECLARE(enum_tx_result, tx_result_enum_t, SCE_OPTIONAL_SAME_VALUE)",
        "/* A `list<string[8]>[2]`: at most 2 elements and the count of those it holds, `len`, in a",
        "typedef struct {\n    sce_static_string_8_t items[2];\n    size_t len;\n} \
         inquiry_string_8_list_2_t;",
        "typedef struct {\n    uint16_t items[4];\n    size_t len;\n} inquiry_uint16_list_4_t;",
        "sce_optional_uint16_t inquiry_world_ask(inquiry_world_t *world, \
         sce_optional_uint32_t age, const inquiry_string_8_list_2_t *wanted);",
        "sce_optional_uint16_t inquiry_begin(inquiry_t *self, inquiry_world_t *world, \
         sce_optional_uint32_t age, const inquiry_string_8_list_2_t *wanted, \
         const inquiry_uint16_list_4_t *codes);",
        "sce_optional_enum_tx_result_t last;",
        "sce_optional_uint8_t limit;",
        "inquiry_uint16_list_4_t marks;",
        // The initial state is written over zeroed bytes, field by field: an
        // absent value is the zeroed bytes, a present one its value and then
        // its flag, a list of a count its elements and then its count.
        "    inquiry_state_t state;\n    memset(&state, 0, sizeof(state));\n",
        "    state.limit.value = 3;\n    state.limit.present = true;\n    \
         state.marks.items[0] = 1;\n    state.marks.items[1] = 2;\n    \
         state.marks.len = 2;\n",
        "#include <stdint.h>\n#include <string.h>\n",
        // A text and a byte string that may be absent: the struct over the
        // buffer of the bound, under its own guard, taken by a pointer.
        "#ifndef SCE_OPTIONAL_STRING_8\n#define SCE_OPTIONAL_STRING_8\n",
        "SCE_OPTIONAL_DECLARE_STRING(8)",
        "SCE_OPTIONAL_DECLARE_BYTES(4)",
        "} sce_static_bytes_4_t;",
        "sce_optional_string_8_t inquiry_world_note(inquiry_world_t *world, \
         const sce_optional_string_8_t *given, const sce_optional_bytes_4_t *seal);",
        "sce_optional_string_8_t inquiry_tag(inquiry_t *self, inquiry_world_t *world, \
         const sce_optional_string_8_t *given, const sce_optional_bytes_4_t *seal, \
         const sce_static_string_8_t *fallback);",
    ] {
        assert!(
            header.contains(expected),
            "the header lacks `{expected}`:\n{header}"
        );
    }
    // No field of the initial state is written by a designated initializer,
    // which C++17, a reader of the header too, does not take.
    let initial = &header[header
        .find("inquiry_initial_state(void) {")
        .expect("the initial state is defined")..];
    let initial = &initial[..initial.find("\n}").expect("the initial state is closed")];
    assert!(!initial.contains("{ ."), "{initial}");
    // Each list type is declared once, whatever number of places writes it.
    assert_eq!(
        header.matches("} inquiry_string_8_list_2_t;").count(),
        1,
        "{header}"
    );
}

/// The checked caller of the C11 header reads a value that may be absent and
/// a list of a count as it runs (docs/adr/0170, the amendment for a value that
/// may be absent, item 5), where no proof holds either to its type: `null` by
/// the struct's `present`; `x.value` where it is present, and where it is not
/// through the function that leaves the clause no value; `x ?? d` as a
/// conditional; an element at an index held within the count, and the count
/// within the places the list has; two values that may be absent by their
/// presence and, where both are present, their bytes; each through the
/// caller's pointer where the header takes one.
///
/// Red if `present_value` in `seam_contract` reads the value of an absent
/// one as it stands, if the `Index` arm reads an element past the count or
/// `c_held` a count past the list's places (a read outside the struct in the
/// machine that makes the call), or if `c_caller_items` in `seam_interface`
/// reads a text that may be absent as a value where it is a pointer.
#[test]
fn a_c11_call_reads_a_value_that_may_be_absent_and_a_list_of_a_count() {
    let header = inquiry(Language::C11);
    let age = "((age).present ? ((sce_seam_int_t)((age).value)) : \
               sce_seam_undefined(&sce_seam_defined))";
    let held = "((((*codes)).len <= sizeof (((*codes)).items) / sizeof (((*codes)).items[0])) \
                ? ((*codes)).len : sizeof (((*codes)).items) / sizeof (((*codes)).items[0]))";
    let first = format!(
        "((sce_seam_int_t)(((*codes)).items[sce_seam_index(((sce_seam_int_t)0ULL), {held}, \
         &sce_seam_defined)]))"
    );
    let text = |place: &str| {
        format!("sce_seam_text((({place}).value).data, sizeof ((({place}).value).data) - 1u)")
    };
    let none = "((void)sce_seam_undefined(&sce_seam_defined), \
                sce_seam_view((const uint8_t *)\"\", 0u))";
    let fallback = "sce_seam_text(((*fallback)).data, sizeof (((*fallback)).data) - 1u)";
    for expected in [
        "static inline bool inquiry_call_begin(inquiry_caller_t *sce_seam_caller, \
         sce_optional_uint32_t age, const inquiry_string_8_list_2_t *wanted, const \
         inquiry_uint16_list_4_t *codes, sce_optional_uint16_t *sce_seam_result, \
         sce_seam_fault_t *sce_seam_fault) {"
            .to_string(),
        format!(
            "    if (!((!(age).present) || ({age} > ((sce_seam_int_t)0ULL))) || \
             !sce_seam_defined) {{"
        ),
        "    if (!((((age).present) ? (((sce_seam_int_t)((age).value))) : \
         (((sce_seam_int_t)60ULL))) >= ((sce_seam_int_t)1ULL)) || !sce_seam_defined) {"
            .to_string(),
        format!(
            "    if (!((((sce_seam_int_t)((*codes)).len) > ((sce_seam_int_t)0ULL)) && \
             ({first} > ((sce_seam_int_t)0ULL))) || !sce_seam_defined) {{"
        ),
        "    const sce_optional_uint16_t result = inquiry_begin(sce_seam_caller->body, \
         sce_seam_caller->world, age, wanted, codes);"
            .to_string(),
        format!(
            "    if (!((((result).present)) ? ((((result).present ? \
             ((sce_seam_int_t)((result).value)) : sce_seam_undefined(&sce_seam_defined)) == \
             {first})) : (true)) || !sce_seam_defined) {{"
        ),
        "static inline bool inquiry_call_tag(inquiry_caller_t *sce_seam_caller, const \
         sce_optional_string_8_t *given, const sce_optional_bytes_4_t *seal, const \
         sce_static_string_8_t *fallback, sce_optional_string_8_t *sce_seam_result, \
         sce_seam_fault_t *sce_seam_fault) {"
            .to_string(),
        format!(
            "    if (!((!((*given)).present) || (((sce_seam_int_t)((((*given)).present ? {} : \
             {none})).len) > ((sce_seam_int_t)0ULL))) || !sce_seam_defined) {{",
            text("(*given)")
        ),
        format!(
            "    if (!(((sce_seam_int_t)(((((*given)).present) ? ({}) : ({fallback}))).len) <= \
             ((sce_seam_int_t)8ULL)) || !sce_seam_defined) {{",
            text("(*given)")
        ),
        "sce_seam_bytes((((*seal)).value).data, (((*seal)).value).len, \
         sizeof ((((*seal)).value).data))"
            .to_string(),
        format!(
            "    if (!((!(result).present) || (((result).present == ((*given)).present && \
             (!(result).present || sce_seam_same_bytes({}, {}))) || \
             sce_seam_same_bytes(((result).present ? {} : {none}), {fallback}))) || \
             !sce_seam_defined) {{",
            text("result"),
            text("(*given)"),
            text("result")
        ),
    ] {
        assert!(
            header.contains(expected.as_str()),
            "the caller lacks `{expected}`:\n{header}"
        );
    }
    // An entry carries a value that may be absent as whether it is present and
    // its value, and a list of a count of integers or of texts as its elements
    // and their count, so `begin` has one; an operation that takes a text or a
    // byte string that may be absent, as `tag` does, is a checked call and has
    // none.
    assert!(
        header.contains("int inquiry_enter_begin(struct inquiry_caller *sce_seam_caller, ")
            && !header.contains("inquiry_enter_tag"),
        "{header}"
    );
}

/// Two lists of byte strings or of texts are compared whole by no clause a
/// C11 call checks: the header of a seam is standard C11, which has no loop
/// inside an expression, and the buffer of a text holds bytes that are no part
/// of it, so the bytes of two such lists are no comparison of them. The header
/// is refused by name, and the Rust unit, which compares the slices, is
/// written. Red if `c_equal` in `seam_contract` is reached for such a list
/// at a call (it asserts, and the generator aborts), or if the clause is left
/// unchecked.
#[test]
fn a_c11_call_refuses_two_lists_of_texts_compared_whole_by_name() {
    let operation = r#"  <sce:operation name="same">
    <sce:param name="a" type="list&lt;string[8]&gt;[2]"/>
    <sce:param name="b" type="list&lt;string[8]&gt;[2]"/>
    <sce:require cond="a === b"/>
  </sce:operation>"#;
    let why = refusal(operation, Language::C11);
    assert!(
        why.contains(
            "the comparison of two lists of byte strings or of texts at a call of C11 in `a === b`"
        ),
        "{why}"
    );
    let unit = probe(operation, Language::Rust).unwrap_or_else(|why| panic!("{why}"));
    assert!(
        unit.contains("if !(a.as_slice() == b.as_slice()) {"),
        "{unit}"
    );
    // A list of numbers is compared by the bytes of the values it holds.
    let numbers = r#"  <sce:operation name="same">
    <sce:param name="a" type="list&lt;uint16&gt;[4]"/>
    <sce:param name="b" type="list&lt;uint16&gt;[4]"/>
    <sce:require cond="a === b"/>
  </sce:operation>"#;
    let header = probe(numbers, Language::C11).unwrap_or_else(|why| panic!("{why}"));
    let held = "((((*a)).len <= sizeof (((*a)).items) / sizeof (((*a)).items[0])) ? \
                ((*a)).len : sizeof (((*a)).items) / sizeof (((*a)).items[0]))";
    let expected = format!(
        "    if (!(((*a)).len == ((*b)).len && sce_seam_same_bytes(sce_seam_items(((*a)).items, \
         {held} * sizeof (((*a)).items[0])), sce_seam_items(((*b)).items, {held} * \
         sizeof (((*b)).items[0])))) || !sce_seam_defined) {{"
    );
    assert!(
        header.contains(&expected),
        "the caller lacks `{expected}`:\n{header}"
    );
}

/// A seam of no value that may be absent and no list of a count writes none
/// of what holds one: the header of `every_form` includes no
/// `sce/c/forge/optional.h`, so every header written before the amendment for a
/// value that may be absent is written as it was. Turns red if
/// `render_seam_c11` sets `holds_optional` for a seam that holds none.
#[test]
fn a_seam_of_no_value_that_may_be_absent_includes_no_header_of_one() {
    let content =
        std::fs::read_to_string(fixture_dir().join("every_form.scxml")).expect("read the seam");
    let (_, header) = generate(&content, "every_form", Language::C11, &fixture_dir())
        .unwrap_or_else(|why| panic!("every_form is refused: {why}"));
    assert!(!header.contains("sce/c/forge/optional.h"), "{header}");
    assert!(!header.contains("_list_"), "{header}");
}
