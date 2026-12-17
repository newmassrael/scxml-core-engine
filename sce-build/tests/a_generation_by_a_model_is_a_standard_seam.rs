// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A value of a schema drafted by a language model is the standard seam
//! `sce:std/model/generation.scxml` (docs/adr/0239): one operation,
//! `generate`, over a world that holds the providers, the schemas the host
//! checks an answer against, and what left the host.
//!
//! # What is held
//!
//! - The seam, its record and its enumeration are read and checked.
//! - The seam generates its interface in Rust and in C11, and every other
//!   backend refuses it by name (docs/adr/0170, D2).
//! - The Rust unit declares the world's six calls and the operation, which
//!   answers its record held inline, each text bounded by its named bound.
//! - The checked caller checks the clauses that read only the parameters and
//!   the record: an answer is whole or empty, the record names the provider
//!   and the input's schema, a model is named once the input was sent, an
//!   argument named by no name is refused, and a refusal of the host's own
//!   sent nothing. Every clause over the world state is the body's proof's.
//! - The enumeration leads with a refusal and ends with its success.
//! - The answer is a personal value in a log of the completion.
//! - The Kani harness, the simulated world and the C11 harness are written
//!   from the contract: the seam uses no form any of them refuses.

use std::path::{Path, PathBuf};
use std::process::Command;

use sce_build::forge::codegen_matrix::SEAM_BACKENDS;
use sce_build::forge::generator::{BodyFields, C11HarnessTarget, HarnessTarget};
use sce_build::generator::Language;
use sce_build::{
    compile_forge_with_imports, seam_c11_harness_file, seam_harness_file, seam_sim_world_file,
    DocumentLabel, ForgeCompileOptions,
};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

/// The seam's path under `stdlib/`.
const SEAM: &str = "model/generation.scxml";

/// The three documents of a generation, each by its path under `stdlib/`.
const DOCUMENTS: &[&str] = &[
    SEAM,
    "model/generation_answered.scxml",
    "model/generation_outcome.scxml",
];

/// The standard document at `relative` under `stdlib/`.
fn standard(relative: &str) -> PathBuf {
    repo_root().join("stdlib").join(relative)
}

/// The one file `language` generates from the standard document at
/// `relative`, named `name`: its source, or the refusal, as its text.
fn generate(relative: &str, name: &str, language: Language) -> Result<String, String> {
    let path = standard(relative);
    let content = std::fs::read_to_string(&path).expect("read the document");
    let output = compile_forge_with_imports(
        &content,
        DocumentLabel::symmetric(name),
        language,
        path.parent().expect("a directory"),
        &ForgeCompileOptions::default(),
    )
    .map_err(|e| e.error.to_string())?;
    assert_eq!(output.files.len(), 1, "a document is one unit");
    Ok(output
        .files
        .into_iter()
        .next()
        .map(|(_, source)| source)
        .expect("one file"))
}

/// Assert that `text` holds each of `lines`.
fn holds(text: &str, lines: &[&str]) {
    for line in lines {
        assert!(text.contains(line), "missing `{line}` in:\n{text}");
    }
}

/// The place of `needle` in `text`.
fn place(text: &str, needle: &str) -> usize {
    text.find(needle)
        .unwrap_or_else(|| panic!("missing `{needle}` in:\n{text}"))
}

/// Each of the three documents is read and checked. Red if a clause of the
/// seam reads a name its scope does not hold, compares two values of
/// different types, or names a field a call's frame leaves out
/// (`forge::seam::check`), and if a record's field is of a type an
/// operation's record does not admit.
#[test]
fn the_documents_of_a_generation_are_checked() {
    for relative in DOCUMENTS {
        let output = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
            .current_dir(repo_root())
            .args(["--error-format=json", "check"])
            .arg(standard(relative))
            .output()
            .expect("run sce-codegen");
        assert!(
            output.status.success(),
            "{relative} is refused: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
}

/// The seam generates its interface in Rust and in C11, and every other
/// backend refuses it, naming the seam and the decision. Red if a world
/// state, a record of texts or a named bound stops generating in either
/// language, or if another backend generates the seam.
#[test]
fn the_seam_generates_in_rust_and_c11_alone() {
    for language in Language::ALL.iter().copied() {
        let generated = generate(SEAM, "generation", language);
        if SEAM_BACKENDS.contains(&language) {
            assert!(
                generated.is_ok(),
                "{language:?}: {}",
                generated.err().unwrap_or_default()
            );
        } else {
            let why = generated
                .err()
                .unwrap_or_else(|| panic!("{language:?} generated the seam"));
            assert!(
                why.contains("seam 'generation'") && why.contains("docs/adr/0170, D2"),
                "{language:?}: {why}"
            );
        }
    }
}

/// The Rust unit: the world's calls, the operation answering its record held
/// inline, the instruction, the input and the answer named by their limits
/// and not their numbers, and the world state documented on the world's
/// trait. Red if a call or the operation is renamed or retyped, if a named
/// bound is written as a number (`string[16384]` for
/// `string[model_input=16384]`), if the world state is taken out of the
/// document, or if the seam gains an abstract state.
#[test]
fn the_rust_unit_declares_the_world_and_the_operation() {
    let rust = generate(SEAM, "generation", Language::Rust).expect("the Rust unit");
    holds(
        &rust,
        &[
            "use super::generation_answered;",
            "pub trait GenerationWorld {",
            "The world state its contracts read:",
            "/// - `admitted`, `bool`, initially `false`.",
            "/// - `sends`, `uint64`, initially `0`.",
            "/// - `sent_input`, `string[model_input=16384]`, initially empty.",
            "/// - `checked_schema`, `string[128]`, initially empty.",
            "fn admit(&mut self, provider: &GenerationText64, instruction: \
             &GenerationTextModelPrompt, input: &GenerationTextModelInput, input_schema: \
             &GenerationText128, answer_schema: &GenerationText128, max_tokens: u32, \
             temperature_milli: u16, within_ms: u32) -> generation_outcome::GenerationOutcome;",
            "fn send(&mut self, provider: &GenerationText64, instruction: \
             &GenerationTextModelPrompt, input: &GenerationTextModelInput, input_schema: \
             &GenerationText128, answer_schema: &GenerationText128, max_tokens: u32, \
             temperature_milli: u16, within_ms: u32) -> generation_outcome::GenerationOutcome;",
            "fn model(&mut self) -> GenerationText128;",
            "fn model_version(&mut self) -> GenerationText64;",
            "fn answer(&mut self) -> GenerationTextModelAnswer;",
            "fn check(&mut self, schema: &GenerationText128, candidate: &GenerationTextModelAnswer) -> bool;",
            "pub trait Generation<W: GenerationWorld>: Sized {",
            "fn generate(&mut self, world: &mut W, provider: &GenerationText64, instruction: \
             &GenerationTextModelPrompt, input: &GenerationTextModelInput, input_schema: \
             &GenerationText128, answer_schema: &GenerationText128, max_tokens: u32, \
             temperature_milli: u16, within_ms: u32) \
             -> generation_answered::GenerationAnsweredPayload<::sce_forge_runtime::portable::Inline>;",
            "pub type GenerationTextModelInput = \
             ::sce_forge_runtime::portable::SceString<16384, \
             ::sce_forge_runtime::portable::Inline>;",
            "pub type GenerationTextModelAnswer = \
             ::sce_forge_runtime::portable::SceString<4096, \
             ::sce_forge_runtime::portable::Inline>;",
        ],
    );
    assert!(
        !rust.contains("pub struct GenerationState"),
        "the seam holds an abstract state, and what left the host is the world's:\n{rust}"
    );
}

/// A function of the unit that takes more inputs than clippy's threshold of
/// seven, the receiver counted, carries the lint's allow, and one within it
/// does not: `admit` and `send` take nine, `generate` ten on the operations'
/// trait and nine on the checked calls', `check` three. The checked caller's
/// methods implement a trait, which the lint does not read. Red if the allow
/// is taken out of the seam unit's Rust template (the world crate's clippy
/// then refuses the unit), or if it is written on every function.
#[test]
fn a_long_signature_of_the_document_carries_the_lints_allow() {
    const ALLOW: &str = "#[allow(clippy::too_many_arguments)]";
    let rust = generate(SEAM, "generation", Language::Rust).expect("the Rust unit");
    let allowed = |decl: &str| {
        let at = rust
            .find(decl)
            .unwrap_or_else(|| panic!("`{decl}` is declared:\n{rust}"));
        rust[..at].trim_end().ends_with(ALLOW)
    };
    for decl in [
        "fn admit(",
        "fn send(",
        "fn generate(&mut self, world: &mut W, ",
        "fn generate(&mut self, provider: ",
    ] {
        assert!(allowed(decl), "`{decl}` carries the allow:\n{rust}");
    }
    for decl in ["fn check(", "fn model(", "fn answer("] {
        assert!(!allowed(decl), "`{decl}` carries no allow:\n{rust}");
    }
    assert_eq!(
        rust.matches(ALLOW).count(),
        4,
        "the four long declarations, and nothing else, carry the allow:\n{rust}"
    );
}

/// The checked caller checks, at every call, the six clauses that read only
/// the parameters and the record; the three over the world state (what left,
/// the check of the answer, the order of the calls) are the body's proof's,
/// since the caller holds no world state. Red if the clause that empties the
/// answer of a refusal, the one that names the provider and the input's
/// schema, the one that names a model once the input was sent, the ceiling
/// of the wait or the temperature, or either clause over what a refusal sent
/// is taken out of `generate`, or if `reads_a_field` in `seam_contract`
/// lets a clause over `world.` reach the caller.
#[test]
fn the_checked_caller_holds_an_answer_whole_or_empty() {
    let rust = generate(SEAM, "generation", Language::Rust).expect("the Rust unit");
    holds(
        &rust,
        &[
            "clause: \"ensures result.outcome === generation_outcome.answered ? \
             len(result.answer) !== 0 : len(result.answer) === 0\"",
            "clause: \"ensures result.provider === provider && \
             result.input_schema === input_schema\"",
            "clause: \"ensures result.sent ? len(result.model) !== 0 : \
             len(result.model) === 0 && len(result.model_version) === 0\"",
            "temperature_milli <= 2000 && within_ms >= 1 && within_ms <= 600000) || \
             result.outcome === generation_outcome.invalid_argument\"",
            "clause: \"ensures !(result.outcome === generation_outcome.invalid_argument || \
             result.outcome === generation_outcome.unknown_provider) || !result.sent\"",
            "result.outcome === generation_outcome.provider_refused) || result.sent\"",
        ],
    );
    for of_the_world in [
        "clause: \"ensures world.",
        "clause: \"ensures (world.",
        "clause: \"ensures !world.",
    ] {
        assert!(
            !rust.contains(of_the_world),
            "a clause over the world state is checked at the call (`{of_the_world}`):\n{rust}"
        );
    }
    assert_eq!(
        rust.matches("clause: \"ensures ").count(),
        6,
        "the clauses over the parameters and the record are six:\n{rust}"
    );
}

/// The enumeration leads with a refusal and ends with its success, in Rust:
/// a holder of the type nothing was written into reads as its first variant
/// (`#[default]`), and a generation nobody finished is not `answered`. A
/// provider that refused, one that could not be reached and an answer of no
/// value of the schema are three variants. Red if `answered` is moved to the
/// head of the enumeration or given the value zero, or if `schema_not_met`
/// is folded into another refusal.
#[test]
fn the_outcome_leads_with_a_refusal() {
    let rust = generate(
        "model/generation_outcome.scxml",
        "generation_outcome",
        Language::Rust,
    )
    .expect("the Rust enumeration");
    holds(
        &rust,
        &[
            "InvalidArgument = 0,",
            "ProviderUnreachable = 5,",
            "ProviderRefused = 6,",
            "SchemaNotMet = 7,",
            "Answered = 8,",
        ],
    );
    let default = place(&rust, "#[default]");
    let leads = place(&rust[default..], "InvalidArgument");
    let succeeds = place(&rust[default..], "Answered");
    assert!(
        leads < succeeds,
        "`Answered` stands before `InvalidArgument`:\n{rust}"
    );
    assert!(
        rust[default..default + leads].lines().count() <= 2,
        "the default variant is not `InvalidArgument`:\n{rust}"
    );
}

/// A `sce-static` statechart that asks for a draft and logs the answer and
/// the provider of the completion, each `<log>` on a row of its own.
const DRAFTER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="drafting" datamodel="sce-static" name="drafter">
  <sce:import kind="seam" src="sce:std/model/generation.scxml" as="generation"/>
  <sce:import kind="enum" src="sce:std/model/generation_outcome.scxml" as="outcome"/>
  <datamodel>
    <data id="provider" sce:type="string[64]" expr="'local'"/>
    <data id="instruction" sce:type="string[256]" expr="'Summarise the week.'"/>
    <data id="input" sce:type="string[256]" expr="'{}'"/>
    <data id="input_schema" sce:type="string[128]" expr="'urn:sce:schema:week_input:1'"/>
    <data id="answer_schema" sce:type="string[128]" expr="'urn:sce:schema:week_draft:1'"/>
  </datamodel>
  <state id="drafting">
    <invoke type="sce:seam" id="draft" sce:operation="generation.generate">
      <param name="provider" expr="provider"/>
      <param name="instruction" expr="instruction"/>
      <param name="input" expr="input"/>
      <param name="input_schema" expr="input_schema"/>
      <param name="answer_schema" expr="answer_schema"/>
      <param name="max_tokens" expr="512"/>
      <param name="temperature_milli" expr="0"/>
      <param name="within_ms" expr="30000"/>
    </invoke>
    <transition event="done.invoke.draft" cond="_event.data.outcome === outcome.answered" target="drafted">
      <log label="logged_answer" expr="_event.data.answer"/>
      <log label="logged_provider" expr="_event.data.provider"/>
    </transition>
    <transition event="done.invoke.draft" cond="_event.data.outcome !== outcome.answered" target="refused"/>
    <transition event="error.seam.contract" target="broken"/>
    <transition event="error.seam.timeout" target="late"/>
  </state>
  <final id="drafted"/>
  <final id="refused"/>
  <final id="broken"/>
  <final id="late"/>
</scxml>
"#;

/// `sce-codegen generate -l rust` of `doc`, written alone into a directory of
/// its own: every generated Rust file, joined, or what it said when it
/// refused.
fn generated_rust(doc: &str) -> Result<String, String> {
    let dir = tempfile::tempdir().expect("tempdir");
    let path = dir.path().join("drafter.scxml");
    std::fs::write(&path, doc).expect("write the statechart");
    let out_dir = dir.path().join("out");
    let output = Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .arg("--workspace-root")
        .arg(repo_root())
        .args(["generate", "-l", "rust", "-o"])
        .arg(&out_dir)
        .arg(&path)
        .output()
        .expect("invoke sce-codegen");
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).into_owned()
            + &String::from_utf8_lossy(&output.stdout));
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

/// The rows of `code` that name `label`.
fn rows<'c>(code: &'c str, label: &str) -> Vec<&'c str> {
    code.lines().filter(|row| row.contains(label)).collect()
}

/// The record `generation_answered` marks the answer personal (docs/adr/0239,
/// D4): a model's text about the input may repeat what the input said of a
/// person, so a statechart that logs it writes `sce-personal`, and the
/// provider, which the record does not mark, is logged as it is. Red if
/// `generation_answered.scxml` stops marking the answer, or if the completion
/// of a call stops keeping the marks of the record it carries.
#[test]
fn the_answer_of_a_generation_is_personal_in_a_log() {
    let code =
        generated_rust(DRAFTER).unwrap_or_else(|why| panic!("the Rust machine is written:\n{why}"));
    let answer = rows(&code, "logged_answer");
    assert!(
        answer.iter().any(|row| row.contains("sce-personal")),
        "the answer is logged as `sce-personal`; its rows:\n{}",
        answer.join("\n")
    );
    let provider = rows(&code, "logged_provider");
    assert!(
        !provider.is_empty() && provider.iter().all(|row| !row.contains("sce-personal")),
        "the provider is logged as it is; its rows:\n{}",
        provider.join("\n")
    );
}

/// The C11 header declares the operation as answering its record, and the
/// world's calls. Red if C11 stops generating a seam of a world state and a
/// record of texts.
#[test]
fn the_c11_header_declares_the_operation_as_answering_its_record() {
    let c11 = generate(SEAM, "generation", Language::C11).expect("the C11 header");
    holds(
        &c11,
        &[
            "#include \"generation_answered.h\"",
            "generation_world_admit(generation_world_t *world, ",
            "generation_world_send(generation_world_t *world, ",
            "generation_world_check(generation_world_t *world, ",
            "GenerationAnsweredPayload_t generation_generate(generation_t *self, generation_world_t *world, ",
        ],
    );
}

/// The Kani harness is written for a body of no field, over a world that
/// holds the world state, and its unwinding bound reaches the input's 16384
/// bytes. Red if the harness refuses a form the contract uses (a conditional,
/// a negation, the equality of two truth values, two texts compared whole),
/// or if the input's bound stops counting among the lengths it unwinds to.
#[test]
fn the_harness_of_a_body_is_written_from_the_contract() {
    let harness = seam_harness_file(
        &standard(SEAM),
        &[],
        &ForgeCompileOptions::default(),
        &HarnessTarget {
            interface: "crate::generated::generation".to_string(),
            body: "HostGeneration".to_string(),
            fields: BodyFields::Unit,
            body_loop_bound: 0,
        },
    )
    .unwrap_or_else(|e| panic!("{}", e.error))
    .expect("the document is a seam");
    holds(
        &harness,
        &[
            "#[kani::unwind(16385)]",
            "admitted",
            "sent_input",
            "checked_schema",
            "conformed",
        ],
    );
}

/// The simulated world is written: it chooses each call's answer and the
/// fields of the call's frame among the values the contract admits. Red if
/// the simulated world refuses a form the world's contracts use, or stops
/// choosing a field a call's frame names.
#[test]
fn the_simulated_world_is_written_from_the_contract() {
    let simulated = seam_sim_world_file(&standard(SEAM), &[], &ForgeCompileOptions::default())
        .unwrap_or_else(|e| panic!("{}", e.error))
        .expect("the document is a seam");
    holds(
        &simulated,
        &[
            "chosen_admitted",
            "chosen_sends",
            "chosen_sent_provider",
            "chosen_sent_input",
            "chosen_pending",
            "chosen_checked",
            "chosen_checked_schema",
            "chosen_conformed",
        ],
    );
}

/// The C11 harness is written too: the seam declares no function of the
/// world, the one form the C11 harness refuses of a standard seam, since the
/// check of an answer is a world call whose verdict the world state keeps.
/// Red if a `<sce:function>` is added to the seam's world, which would leave
/// a C11 body of it without a proof.
#[test]
fn the_c11_harness_of_a_body_is_written() {
    let harness = seam_c11_harness_file(
        &standard(SEAM),
        &[],
        &ForgeCompileOptions::default(),
        &C11HarnessTarget {
            interface: PathBuf::from("/work/generation.h"),
            body: PathBuf::from("/work/generation.c"),
        },
    )
    .unwrap_or_else(|e| panic!("{}", e.error))
    .expect("the document is a seam");
    holds(&harness.text, &["sce_seam_proof_operation_generate"]);
}
