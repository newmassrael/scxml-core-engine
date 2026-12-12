// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! A sign-in through an identity provider is the standard seam
//! `sce:std/auth/identity.scxml` (docs/adr/0212): two operations, `begin` and
//! `finish`, over a world that holds the flows, the provider and the clock.
//!
//! # What is held
//!
//! - The seam, its two records and its two enumerations are read and checked.
//! - The seam generates its interface in Rust and in C11, and every other
//!   backend refuses it by name (docs/adr/0170, D2).
//! - The Rust unit declares the world's fourteen calls and the two
//!   operations, each operation answering its record held inline, and
//!   documents the world state the promises are stated over. `begin` and the
//!   two world calls that open a flow take what the document asks of the
//!   authentication: a maximum age that may be absent and a list of context
//!   classes.
//! - The checked caller checks the clauses that say an answer is whole or
//!   empty, that a lifetime outside one second to an hour is refused and
//!   that a context class named by no name is, which read only the
//!   parameters and the record, and leaves every clause over the world state
//!   to the body's proof.
//! - A clause that is a conditional is checked by an `if` whose condition
//!   and branch values stand bare, as the warnings of a checked caller's unit
//!   ask.
//! - Both enumerations lead with a refusal and end with their success, so a
//!   holder nothing was written into reads as no sign-in (docs/adr/0212, D5).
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
const SEAM: &str = "auth/identity.scxml";

/// The five documents of the sign-in, each by its path under `stdlib/`.
const DOCUMENTS: &[&str] = &[
    SEAM,
    "auth/identity_begun.scxml",
    "auth/identity_finished.scxml",
    "auth/identity_begin_outcome.scxml",
    "auth/identity_finish_outcome.scxml",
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

/// Each of the five documents is read and checked. Red if a clause of the
/// seam reads a name its scope does not hold, compares two values of
/// different types, or names a field a call's frame leaves out
/// (`forge::seam::check`), and if a record's field is of a type an operation's
/// record does not admit.
#[test]
fn the_documents_of_a_sign_in_are_checked() {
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
        let generated = generate(SEAM, "identity", language);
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
                why.contains("seam 'identity'") && why.contains("docs/adr/0170, D2"),
                "{language:?}: {why}"
            );
        }
    }
}

/// The Rust unit: the world's calls, the two operations, each answering its
/// record held inline, the callback named by its limit and not its number,
/// and the world state documented on the world's trait. Red if a call or an
/// operation of the document is renamed or retyped, if the callback's bound
/// is written as a number (`string[16384]` for
/// `string[identity_callback=16384]`), if the world state is taken out of
/// the document, if `begin` stops taking the maximum age as a value that may
/// be absent or the context classes as a list, or if the world stops
/// answering the time and the class of the authentication as values that may
/// be absent.
#[test]
fn the_rust_unit_declares_the_world_and_the_two_operations() {
    let rust = generate(SEAM, "identity", Language::Rust).expect("the Rust unit");
    holds(
        &rust,
        &[
            "use super::identity_begun;",
            "use super::identity_finished;",
            "pub trait IdentityWorld {",
            "The world state its contracts read:",
            "/// - `flow_spends`, `uint32`, initially `0`.",
            "/// - `last_spent`, `string[64]`, initially empty.",
            "/// - `spent_lifetime_s`, `uint32`, initially `0`.",
            "/// - `spent_max_age_s`, `optional<uint32>`, initially absent.",
            "/// - `spent_acr`, `list<string[256]>[8]`, initially empty.",
            "/// - `token_auth_ms`, `optional<int64>`, initially absent.",
            "/// - `token_acr`, `optional<string[256]>`, initially absent.",
            "fn may_begin(&mut self, provider: &IdentityText64, redirect: &IdentityText2048, \
             lifetime_s: u32, max_age_s: Option<u32>, acr: \
             &::sce_forge_runtime::portable::BoundedList<IdentityText256, 8, \
             ::sce_forge_runtime::portable::Inline>) -> identity_begin_outcome::IdentityBeginOutcome;",
            "fn open(&mut self, provider: &IdentityText64, redirect: &IdentityText2048, \
             lifetime_s: u32, max_age_s: Option<u32>, acr: \
             &::sce_forge_runtime::portable::BoundedList<IdentityText256, 8, \
             ::sce_forge_runtime::portable::Inline>) -> IdentityText64;",
            "fn address(&mut self, flow_id: &IdentityText64) -> IdentityText8192;",
            "fn claim(&mut self, flow_id: &IdentityText64, callback: &IdentityTextIdentityCallback) \
             -> identity_finish_outcome::IdentityFinishOutcome;",
            "fn verify(&mut self, flow_id: &IdentityText64, callback: &IdentityTextIdentityCallback) \
             -> identity_finish_outcome::IdentityFinishOutcome;",
            "fn issuer(&mut self, flow_id: &IdentityText64) -> IdentityText1024;",
            "fn subject(&mut self, flow_id: &IdentityText64) -> IdentityText256;",
            "fn email(&mut self, flow_id: &IdentityText64) -> IdentityText254;",
            "fn email_verified(&mut self, flow_id: &IdentityText64) -> bool;",
            "fn display_name(&mut self, flow_id: &IdentityText64) -> IdentityText256;",
            "fn issued_ms(&mut self, flow_id: &IdentityText64) -> i64;",
            "fn multi_factor(&mut self, flow_id: &IdentityText64) -> bool;",
            "fn auth_time_ms(&mut self, flow_id: &IdentityText64) -> Option<i64>;",
            "fn context_class(&mut self, flow_id: &IdentityText64) -> Option<IdentityText256>;",
            "pub trait Identity<W: IdentityWorld>: Sized {",
            "fn begin(&mut self, world: &mut W, provider: &IdentityText64, \
             redirect: &IdentityText2048, lifetime_s: u32, max_age_s: Option<u32>, acr: \
             &::sce_forge_runtime::portable::BoundedList<IdentityText256, 8, \
             ::sce_forge_runtime::portable::Inline>) \
             -> identity_begun::IdentityBegunPayload<::sce_forge_runtime::portable::Inline>;",
            "fn finish(&mut self, world: &mut W, flow_id: &IdentityText64, \
             callback: &IdentityTextIdentityCallback) \
             -> identity_finished::IdentityFinishedPayload<::sce_forge_runtime::portable::Inline>;",
            "pub type IdentityTextIdentityCallback = \
             ::sce_forge_runtime::portable::SceString<16384, \
             ::sce_forge_runtime::portable::Inline>;",
        ],
    );
    assert!(
        !rust.contains("pub struct IdentityState"),
        "the seam holds an abstract state, and the flows are the world's:\n{rust}"
    );
}

/// The checked caller checks, at every call, that an answer is whole or
/// empty, that an empty argument is refused, that a lifetime outside one
/// second to an hour is and that a context class named by no name is, the
/// clauses that read only the parameters and the record; a clause over the
/// world state is the body's proof's, since the caller holds no world state:
/// what a verified answer's authentication is held to is among those, since
/// what the flow asked is the world's to remember. Red if the clause that
/// empties the claims of a refusal is taken out of `finish` or the one that
/// empties the address out of `begin`, if the ceiling of a flow's lifetime
/// is moved or dropped from `begin`, if a refusal may answer `multi_factor`,
/// the time of an authentication or its class, if `begin` stops reading each
/// of the eight classes it may be given, or if `reads_a_field` in
/// `seam_contract` lets a clause over `world.` reach the caller.
#[test]
fn the_checked_caller_holds_an_answer_whole_or_empty() {
    let rust = generate(SEAM, "identity", Language::Rust).expect("the Rust unit");
    holds(
        &rust,
        &[
            "clause: \"ensures result.outcome === identity_begin_outcome.begun ? \
             len(result.flow_id) !== 0",
            "clause: \"ensures (len(provider) !== 0 && len(redirect) !== 0 && lifetime_s >= 1 \
             && lifetime_s <= 3600 && (len(acr) <= 0 || len(acr[0]) !== 0) && ",
            "&& (len(acr) <= 7 || len(acr[7]) !== 0)) || \
             result.outcome === identity_begin_outcome.invalid_argument\"",
            "&& result.issued_ms === 0 && !result.multi_factor && \
             result.auth_time_ms === null && result.acr === null\"",
            "clause: \"ensures result.outcome === identity_finish_outcome.verified ? \
             len(result.issuer) !== 0",
            "clause: \"ensures len(flow_id) !== 0 || \
             result.outcome === identity_finish_outcome.unknown_flow\"",
        ],
    );
    for of_the_world in [
        "clause: \"ensures world.",
        "clause: \"ensures (world.",
        "clause: \"ensures old(world.",
        "clause: \"ensures !world.",
    ] {
        assert!(
            !rust.contains(of_the_world),
            "a clause over the world state is checked at the call (`{of_the_world}`):\n{rust}"
        );
    }
    assert_eq!(
        rust.matches("clause: \"ensures ").count(),
        4,
        "the clauses over the parameters and the record are two of each operation:\n{rust}"
    );
}

/// A clause that is a conditional is checked by an `if` whose condition and
/// branch values stand bare, since the unit of a checked caller allows no
/// warning and Rust warns of parentheses around either (`unused_parens`);
/// each operand inside keeps its own. Red if the Rust conditional of
/// `seam_contract` writes its condition or a branch inside parentheses of
/// its own again, or drops the pair around the whole conditional that `!`
/// reads.
#[test]
fn a_conditional_clause_is_checked_with_its_condition_and_branches_bare() {
    let rust = generate(SEAM, "identity", Language::Rust).expect("the Rust unit");
    holds(
        &rust,
        &[
            "if !(if result.outcome == identity_begin_outcome::IdentityBeginOutcome::Begun { \
             ((result.flow_id.as_bytes().len() as i128) != 0i128) && \
             ((result.address.as_bytes().len() as i128) != 0i128) } else { \
             ((result.flow_id.as_bytes().len() as i128) == 0i128) && \
             ((result.address.as_bytes().len() as i128) == 0i128) }) {",
            "if !(if result.outcome == identity_finish_outcome::IdentityFinishOutcome::Verified { \
             ((result.issuer.as_bytes().len() as i128) != 0i128) && \
             ((result.subject.as_bytes().len() as i128) != 0i128) } else { ",
        ],
    );
    assert!(
        !rust.contains("if (result."),
        "a conditional's condition stands inside parentheses of its own:\n{rust}"
    );
}

/// Each enumeration leads with a refusal and ends with its success, in
/// every language that generates one: a holder of the type nothing was
/// written into reads as its first variant in Rust (`#[default]`), and a
/// sign-in nobody finished is not `verified`. A person who declined and a
/// provider that refused are two variants. Red if `verified` or `begun` is
/// moved to the head of its enumeration, or given the value zero, or if
/// `declined` is folded back into `provider_refused`.
#[test]
fn each_outcome_leads_with_a_refusal() {
    for (relative, name, first, success, numbered) in [
        (
            "auth/identity_finish_outcome.scxml",
            "identity_finish_outcome",
            "UnknownFlow",
            "Verified",
            &[
                "UnknownFlow = 0,",
                "Declined = 4,",
                "ProviderRefused = 5,",
                "Verified = 14,",
            ] as &[&str],
        ),
        (
            "auth/identity_begin_outcome.scxml",
            "identity_begin_outcome",
            "InvalidArgument",
            "Begun",
            &["InvalidArgument = 0,", "Begun = 4,"] as &[&str],
        ),
    ] {
        let rust = generate(relative, name, Language::Rust).expect("the Rust enumeration");
        holds(&rust, numbered);
        let default = place(&rust, "#[default]");
        let leads = place(&rust[default..], first);
        let succeeds = place(&rust[default..], success);
        assert!(
            leads < succeeds,
            "{name}: `{success}` stands before `{first}`:\n{rust}"
        );
        assert!(
            rust[default..default + leads].lines().count() <= 2,
            "{name}: the default variant is not `{first}`:\n{rust}"
        );
    }
}

/// The C11 header declares each operation as answering its record, and the
/// world's calls. Red if C11 stops generating a seam of a world state and a
/// record of texts.
#[test]
fn the_c11_header_declares_both_operations_as_answering_their_records() {
    let c11 = generate(SEAM, "identity", Language::C11).expect("the C11 header");
    holds(
        &c11,
        &[
            "#include \"identity_begun.h\"",
            "#include \"identity_finished.h\"",
            "identity_world_may_begin(identity_world_t *world, ",
            "identity_world_claim(identity_world_t *world, ",
            "identity_world_auth_time_ms(identity_world_t *world, ",
            "identity_world_context_class(identity_world_t *world, ",
            "IdentityBegunPayload_t identity_begin(identity_t *self, identity_world_t *world, ",
            "IdentityFinishedPayload_t identity_finish(identity_t *self, identity_world_t *world, ",
        ],
    );
}

/// The Kani harness is written for a body of no field, over a world that
/// holds the world state, and its unwinding bound reaches the callback's
/// 16384 bytes. Red if the harness refuses a form the contract uses (a
/// conditional, a negation, the equality of two truth values, a value that
/// may be absent read where a clause proves it present, an element of a list
/// read behind a test of the list's count, two lists compared whole), or if
/// the callback's bound stops counting among the lengths it unwinds to.
#[test]
fn the_harness_of_a_body_is_written_from_the_contract() {
    let harness = seam_harness_file(
        &standard(SEAM),
        &[],
        &ForgeCompileOptions::default(),
        &HarnessTarget {
            interface: "crate::generated::identity".to_string(),
            body: "HostIdentity".to_string(),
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
            "flow_spends",
            "spent_lifetime_s",
            "token_expires_ms",
            "spent_max_age_s",
            "spent_acr",
            "token_auth_ms",
            "token_acr",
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
            "chosen_flow_spends",
            "chosen_last_lifetime_s",
            "chosen_last_spent",
            "chosen_proved",
            "chosen_spent_lifetime_s",
            "chosen_last_max_age_s",
            "chosen_last_acr",
            "chosen_spent_acr",
            "chosen_token_auth_ms",
            "chosen_token_acr",
        ],
    );
}

/// The C11 harness is written too: the seam declares no function of the
/// world, the one form the C11 harness refuses of a standard seam. Red if a
/// `<sce:function>` is added to the seam's world, which would leave a C11 body
/// of it without a proof.
#[test]
fn the_c11_harness_of_a_body_is_written() {
    let harness = seam_c11_harness_file(
        &standard(SEAM),
        &[],
        &ForgeCompileOptions::default(),
        &C11HarnessTarget {
            interface: PathBuf::from("/work/identity.h"),
            body: PathBuf::from("/work/identity.c"),
        },
    )
    .unwrap_or_else(|e| panic!("{}", e.error))
    .expect("the document is a seam");
    holds(
        &harness.text,
        &[
            "sce_seam_proof_operation_begin",
            "sce_seam_proof_operation_finish",
        ],
    );
}
