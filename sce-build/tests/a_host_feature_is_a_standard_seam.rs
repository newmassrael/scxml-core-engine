// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The host features a statechart invoked by a type of its own (the MAC, the
//! random bytes, the bearer credentials, the COSE_Sign1 verification and the
//! password check) are standard seams (docs/adr/0170, the amendment of
//! 2026-12-07), so every call of one is a contracted call of a seam.
//!
//! # What is held
//!
//! - Each of the five documents is read and checked as a seam.
//! - Each generates its interface in Rust and in C11, and every other backend
//!   refuses it by name (docs/adr/0170, D2). An operation answers the record
//!   its event schema declares, held inline in Rust where the record holds a
//!   byte string or a text, and a function of the world is a method of the
//!   world, documented as one.
//! - The Rust checked caller checks the clauses over an operation's
//!   parameters and the fields of its record, and leaves a clause that applies
//!   a function of the world to the body's proof.
//! - The Kani harness answers a function of the world from a memo of the
//!   answers it chose, so the same arguments answer the same, and both the
//!   world's call and an operation's postcondition apply it through that memo;
//!   the simulated world keeps a memo of its own.
//! - A C11 harness of a seam whose contract applies a function is refused by
//!   name, since the Rust harness alone applies one.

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

/// The five standard seams of the host features, each by its path under
/// `stdlib/` and the name its root declares.
const HOST_FEATURE_SEAMS: &[(&str, &str)] = &[
    ("crypto/random_source.scxml", "random_source"),
    ("crypto/mac.scxml", "mac"),
    ("crypto/cose_verify.scxml", "cose_verify"),
    ("auth/password.scxml", "password"),
    ("auth/credential.scxml", "credential"),
];

/// The standard document at `relative` under `stdlib/`.
fn standard(relative: &str) -> PathBuf {
    repo_root().join("stdlib").join(relative)
}

/// The one file `language` generates from the standard seam at `relative`,
/// named `name`: its source, or the refusal, as its text.
fn generate(relative: &str, name: &str, language: Language) -> Result<String, String> {
    let path = standard(relative);
    let content = std::fs::read_to_string(&path).expect("read the seam");
    let output = compile_forge_with_imports(
        &content,
        DocumentLabel::symmetric(name),
        language,
        path.parent().expect("a directory"),
        &ForgeCompileOptions::default(),
    )
    .map_err(|e| e.error.to_string())?;
    assert_eq!(output.files.len(), 1, "a seam is one unit");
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

/// Each of the five documents is read and checked as a seam, its records and
/// enumerations read from the library. Red if the reader refuses a function
/// of the world (`read_function` in `forge::parser::seam`), a record of a
/// byte string or a text (`admits_in_record` in `forge::seam`), or a contract
/// that applies a function (`judge_clauses`' `functions`).
#[test]
fn every_host_feature_seam_is_checked() {
    for (relative, _) in HOST_FEATURE_SEAMS {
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

/// Each of the five generates its interface in Rust and in C11, and every
/// other backend refuses it, naming the seam and the decision. Red if a
/// function of the world, a record of a byte string or a text, or a record's
/// line stops generating in either language, or if another backend generates
/// a seam.
#[test]
fn every_host_feature_seam_generates_in_rust_and_c11_alone() {
    for (relative, name) in HOST_FEATURE_SEAMS {
        for language in Language::ALL.iter().copied() {
            let generated = generate(relative, name, language);
            if SEAM_BACKENDS.contains(&language) {
                assert!(
                    generated.is_ok(),
                    "{relative} ({language:?}): {}",
                    generated.err().unwrap_or_default()
                );
            } else {
                let why = generated
                    .err()
                    .unwrap_or_else(|| panic!("{language:?} generated the seam {relative}"));
                assert!(
                    why.contains(&format!("seam '{name}'")) && why.contains("docs/adr/0170, D2"),
                    "{relative} ({language:?}): {why}"
                );
            }
        }
    }
}

/// The Rust unit of the MAC: the function `hmac` is a method of the world,
/// documented as a function, the operation answers its record held inline,
/// and the checked caller checks the clause over the record's tag and leaves
/// the one that applies `hmac` to the body's proof. Red if `record_type` in
/// `seam_interface` names the record's payload with no storage, if
/// `world_call_head` documents a function as a call, or if `reads_a_field`
/// lets a clause that applies a function reach the checked caller, which
/// cannot apply it.
#[test]
fn the_mac_is_a_function_of_the_world_and_a_record_in_rust() {
    let rust = generate("crypto/mac.scxml", "mac", Language::Rust).expect("the Rust unit");
    holds(
        &rust,
        &[
            "use super::mac_tagged;",
            "The function `hmac` of the world",
            "fn hmac(&mut self, key_id: &MacText64, message: &MacBytesMacMessage) -> MacBytes32;",
            "fn key(&mut self, key_id: &MacText64) -> mac_outcome::MacOutcome;",
            "fn tag(&mut self, world: &mut W, key_id: &MacText64, message: &MacBytesMacMessage) \
             -> mac_tagged::MacTaggedPayload<::sce_forge_runtime::portable::Inline>;",
            "(result.tag.as_slice().len() as i128)",
        ],
    );
    assert!(
        !rust.contains(
            "clause: \"ensures result.outcome !== mac_outcome.tagged || result.tag === hmac"
        ),
        "a clause that applies a function is checked at the call:\n{rust}"
    );
}

/// A record of no byte string and no text is its payload as it is, with no
/// storage; one that holds either is held inline. Red if `record_type` names
/// the storage of every record, or of none.
#[test]
fn a_record_names_its_storage_only_where_it_holds_a_sequence() {
    let password =
        generate("auth/password.scxml", "password", Language::Rust).expect("the Rust unit");
    holds(
        &password,
        &[
            "fn matches(&mut self, password: &PasswordText1024, hash: &PasswordText128) -> bool;",
            "-> password_checked::PasswordCheckedPayload;",
        ],
    );
    let credential =
        generate("auth/credential.scxml", "credential", Language::Rust).expect("the Rust unit");
    holds(
        &credential,
        &[
            "fn mint(&mut self, name: &CredentialText256, ttl_s: u32) -> CredentialText64;",
            "-> credential_issued::CredentialIssuedPayload<::sce_forge_runtime::portable::Inline>;",
            "-> credential_revoked::CredentialRevokedPayload;",
        ],
    );
}

/// The password seam states the hash beside the check (docs/adr/0170, the
/// amendment of 2026-12-09): the operation `hash` answers its record held
/// inline, and the world gives the two calls a body proves it by, `admit` and
/// `make`, beside the function `matches` both operations apply. Red if the
/// operation or either call is dropped from `stdlib/auth/password.scxml`, or
/// the record `password_hashed` stops being read as one that holds a text.
#[test]
fn the_password_seam_hashes_a_password_and_checks_it() {
    let password =
        generate("auth/password.scxml", "password", Language::Rust).expect("the Rust unit");
    holds(
        &password,
        &[
            "use super::password_hashed;",
            "fn admit(&mut self) -> password_hash_outcome::PasswordHashOutcome;",
            "fn make(&mut self, password: &PasswordText1024) -> PasswordText128;",
            "fn hash(&mut self, world: &mut W, password: &PasswordText1024) \
             -> password_hashed::PasswordHashedPayload<::sce_forge_runtime::portable::Inline>;",
            "fn verify(&mut self, world: &mut W, ",
        ],
    );
}

/// The C11 header of the MAC declares the function `hmac` as a call of the
/// world and the operation as answering its record. Red if C11 stops
/// generating a seam of a function or of a record of a byte string.
#[test]
fn the_mac_is_a_call_of_the_world_and_a_record_in_c11() {
    let c11 = generate("crypto/mac.scxml", "mac", Language::C11).expect("the C11 header");
    holds(
        &c11,
        &[
            "#include \"mac_tagged.h\"",
            "The function `hmac` of the world",
            "mac_world_hmac(mac_world_t *world, ",
            "MacTaggedPayload_t mac_tag(mac_t *self, mac_world_t *world, ",
        ],
    );
}

/// The Kani harness of the MAC for a body of no field.
fn mac_harness() -> String {
    seam_harness_file(
        &standard("crypto/mac.scxml"),
        &[],
        &ForgeCompileOptions::default(),
        &HarnessTarget {
            interface: "crate::generated::mac".to_string(),
            body: "KeystoreMac".to_string(),
            fields: BodyFields::Unit,
            body_loop_bound: 0,
        },
    )
    .unwrap_or_else(|e| panic!("{}", e.error))
    .expect("the document is a seam")
}

/// The harness answers `hmac` from a memo keyed by its arguments: the world's
/// call `hmac` applies it, and so does the postcondition of `tag`, so a body
/// that answers another tag than the world's for the same key and message
/// breaks it. The unwinding bound reaches the message's 4096 bytes. Red if a
/// function is chosen afresh at each application (`harness_functions` in
/// `seam_harness`), if the world's call does not answer through the memo
/// (`applied_in_world`), or if the postcondition reads another value than
/// the memo's (`Translator::apply`).
#[test]
fn the_harness_answers_a_function_from_its_memo() {
    let harness = mac_harness();
    holds(
        &harness,
        &[
            "pub struct HarnessFunctions {",
            "pub hmac: core::cell::RefCell<Vec<((Vec<u8>, Vec<u8>, ), ",
            "pub functions: HarnessFunctions,",
            "functions: HarnessFunctions::default()",
            "pub fn sce_apply_hmac(&self, arg0: &[u8], arg1: &[u8]) -> ",
            "let key = (arg0.to_vec(), arg1.to_vec(), );",
            "self.sce_apply_hmac(key_id.as_bytes(), message.as_slice())",
            "world.sce_apply_hmac(key_id.as_bytes(), message.as_slice()).as_slice()",
            "#[kani::unwind(4097)]",
        ],
    );
}

/// The simulated world of the MAC answers `hmac` as a call of no contract the
/// first time it is given a key and a message, and as it did from then on;
/// the call `key`, which is no function, keeps no memo. Red if the memo is
/// dropped (`memo` in `seam_sim_world`), or kept for a call.
#[test]
fn the_simulated_world_answers_a_function_as_it_did_before() {
    let simulated = seam_sim_world_file(
        &standard("crypto/mac.scxml"),
        &[],
        &ForgeCompileOptions::default(),
    )
    .unwrap_or_else(|e| panic!("{}", e.error))
    .expect("the document is a seam");
    holds(
        &simulated,
        &[
            "sce_hmac_answers: Vec<(String, ",
            "SimAnswer::write(key_id, &mut sce_key);",
            "SimAnswer::write(message, &mut sce_key);",
            "if let Some((_, held)) = self.sce_hmac_answers.iter().find(|(given, _)| *given == sce_key) {",
            "self.sce_hmac_answers.push((sce_key, answer.1.clone()));",
        ],
    );
    assert!(
        !simulated.contains("sce_key_answers"),
        "a call keeps a memo:\n{simulated}"
    );
}

/// A C11 harness of a seam whose postcondition applies a function of the
/// world is refused, naming the function, since CBMC is given no memo of it.
/// Red if `Translator::apply` writes an application in C11, which would read
/// a value no world of the harness holds.
#[test]
fn a_c11_harness_of_a_seam_that_applies_a_function_is_refused_by_name() {
    let refused = seam_c11_harness_file(
        &standard("crypto/mac.scxml"),
        &[],
        &ForgeCompileOptions::default(),
        &C11HarnessTarget {
            interface: PathBuf::from("/work/mac.h"),
            body: PathBuf::from("/work/mac.c"),
        },
    )
    .err()
    .unwrap_or_else(|| panic!("a C11 harness of the MAC was written"))
    .error
    .to_string();
    assert!(
        refused.contains("the function `hmac` of the world, which the Rust harness alone applies"),
        "{refused}"
    );
}
