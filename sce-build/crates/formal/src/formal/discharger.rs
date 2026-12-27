// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The discharger of the generator's inductive obligations (docs/adr/0169, D2
//! and D6), and the judgment it writes of each: what an executor of the
//! integrator runs for an obligation, so that a judgment the judge reads is
//! written by the generator from a run of the discharger the obligation
//! manifest names, and never by hand.
//!
//! An inductive obligation is asked of the pinned Apalache in one step, as
//! Houdini asks a candidate ([`super::houdini::ApalacheChecker`]): its base
//! from `Init`, its step of one action from a state of the type that
//! satisfies every candidate, checking the one candidate it is of. The run
//! is given the constants its key reads
//! ([`super::document_flat::obligation_constants`]) and the events of the
//! limits as `Outside` ([`super::outside::stage`]), over the flat module and
//! the assumptions the derivation wrote. Apalache's answer is the run's
//! outcome: the obligation holds, it is refuted, or the run reached no
//! verdict (a signal ended it, its heap ran out, it answered what judges
//! nothing, or the document's constants are not the build's to give), and a
//! run with no verdict is never a judgment ([`Judgment::of`]).
//!
//! What it writes is deterministic: the obligations in the order of the
//! manifest, each judgment's fields in the order of its schema, and an
//! Ed25519 signature a function of the key and of the bytes it signs (RFC
//! 8032), so one run signed twice is one record. Two runs of one obligation
//! differ only in what the tool printed (`output_sha256`) and the host they
//! ran on (`ran_on`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::apalache;
use super::attestation::{Judgment, KeyPair, Outcome, Run};
use super::discharge::Tool;
use super::document_flat::obligation_constants;
use super::houdini::{self, ApalacheChecker};
use super::obligations::{inductive_name, Manifest, ModelRecord, Obligation, Written, INITIAL};
use super::outside;
use super::tla_lex;
use super::tlc;
use super::toolchain;
use super::{FormalError, WorkDir};

/// The discharger this module runs, the first an inductive obligation names.
pub const DISCHARGER: &str = "apalache";

/// One inductive obligation chosen to be discharged, with what it is stated
/// of.
#[derive(Debug, Clone, Copy)]
pub struct Chosen<'a> {
    pub obligation: &'a Obligation,
    pub record: &'a ModelRecord,
    pub written: &'a Written,
    /// The candidate invariant it is of.
    pub candidate: &'a str,
    /// [`INITIAL`], or the action of `Next` whose step it is of.
    pub case: &'a str,
}

/// The inductive obligations of `manifest` that `names` names, every one
/// where it names none, in the order of the manifest, each with the model of
/// its document among `written`; or `formal/declaration` naming each name
/// that is no inductive obligation the generator derives of the documents.
pub fn chosen<'a>(
    manifest: &'a Manifest,
    written: &'a [Written],
    names: &[String],
) -> Result<Vec<Chosen<'a>>, FormalError> {
    let by_name: BTreeMap<&str, &Obligation> = manifest
        .obligations
        .iter()
        .map(|obligation| (obligation.name.as_str(), obligation))
        .collect();
    let mut all = Vec::new();
    for document in &manifest.documents {
        let Some(record) = &document.model else {
            continue;
        };
        let Some(model) = written.iter().find(|w| w.document == document.document) else {
            continue;
        };
        for candidate in &record.invariant {
            let cases =
                std::iter::once(INITIAL).chain(record.actions.iter().map(|a| a.name.as_str()));
            for case in cases {
                let name = inductive_name(&document.document, candidate, case);
                if let Some(&obligation) = by_name.get(name.as_str()) {
                    all.push(Chosen {
                        obligation,
                        record,
                        written: model,
                        candidate,
                        case,
                    });
                }
            }
        }
    }
    if names.is_empty() {
        return Ok(all);
    }
    let mut problems = Vec::new();
    for name in names {
        if all.iter().any(|chosen| chosen.obligation.name == *name) {
            continue;
        }
        problems.push(match by_name.get(name.as_str()) {
            Some(obligation) => format!(
                "{name}: an obligation of the kind {}, which this discharger does not run",
                obligation.kind
            ),
            None => format!(
                "{name}: the generator derives no obligation of that name of these documents \
                 at these limits"
            ),
        });
    }
    if !problems.is_empty() {
        return Err(FormalError::Declaration {
            manifest: "the obligations named (--obligation)".to_string(),
            problems,
        });
    }
    let named: BTreeSet<&str> = names.iter().map(String::as_str).collect();
    Ok(all
        .into_iter()
        .filter(|chosen| named.contains(chosen.obligation.name.as_str()))
        .collect())
}

/// How the discharge of one obligation ended: its outcome, what refutes it
/// where it is refuted, why it reached no verdict where it reached none, and
/// what the tool printed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ended {
    pub outcome: Outcome,
    pub detail: Option<String>,
    pub why: Option<String>,
    pub output: String,
}

impl Ended {
    /// A run that reached no verdict, for `why`, having printed nothing.
    fn unjudged(outcome: Outcome, why: String) -> Self {
        Self {
            outcome,
            detail: None,
            why: Some(why),
            output: String::new(),
        }
    }
}

/// What Apalache's `answer` to the obligation that `candidate` holds in
/// `case` concludes.
pub fn ended(case: &str, candidate: &str, answer: apalache::Answer) -> Ended {
    let (outcome, detail, why) = match answer.status {
        apalache::HOLDS => (Outcome::Holds, None, None),
        apalache::VIOLATED => (Outcome::Refuted, Some(refutation(case, candidate)), None),
        _ if apalache::exhausted(&answer) => (Outcome::OutOfMemory, None, Some(answer.ending())),
        other => (
            Outcome::CouldNotRun,
            None,
            Some(format!("Apalache answered {other}, which judged nothing")),
        ),
    };
    Ended {
        outcome,
        detail,
        why,
        output: answer.output,
    }
}

/// What a refutation of the obligation that `candidate` holds in `case` says.
fn refutation(case: &str, candidate: &str) -> String {
    if case == INITIAL {
        format!("an initial state violates {candidate}")
    } else {
        format!(
            "a step of {case} from a state of its type that satisfies every candidate ends in \
             one that violates {candidate}"
        )
    }
}

/// What a discharge is run with: the pinned Apalache and the Java it runs on,
/// the memory it is given, and the events of the limits the obligations were
/// derived at.
#[derive(Debug, Clone, Copy)]
pub struct Discharging<'a> {
    pub tools: apalache::Tools<'a>,
    pub memory: tlc::Memory,
    pub outside: &'a [String],
}

/// Discharge `chosen` as `with` says, in a directory of its own: how the run
/// ended, or why it could not be asked (no Apalache, no Java, a directory
/// that cannot be written).
pub fn discharge(chosen: &Chosen<'_>, with: Discharging<'_>) -> Result<Ended, FormalError> {
    let model = &chosen.written.model;
    let constants = match obligation_constants(&model.tables) {
        Ok(constants) => constants,
        Err(why) => return Ok(Ended::unjudged(Outcome::CouldNotRun, why)),
    };
    let Some(obligation) = asked(chosen) else {
        return Err(FormalError::Declaration {
            manifest: chosen.obligation.name.clone(),
            problems: vec![format!("{} is no action of the model's Next", chosen.case)],
        });
    };
    let sources = WorkDir::new("discharge")?;
    let flat = model.flat_module();
    let staged = outside::stage(&flat, &format!("{flat}.cfg"), &constants, with.outside);
    let files = [
        (format!("{flat}.tla"), model.flat.as_str()),
        (
            format!("{}.tla", model.assumptions_module()),
            model.assumptions.as_str(),
        ),
        (staged.file.0.clone(), staged.file.1.as_str()),
    ];
    for (name, text) in &files {
        let path = sources.path().join(name);
        std::fs::write(&path, text).map_err(|e| FormalError::ToolUnavailable {
            tool: "a working directory".to_string(),
            detail: format!("cannot write {}: {e}", path.display()),
        })?;
    }
    // The staged module extends the flat module and declares no variable of
    // its own, so a step starts from every variable of the flat module.
    let variables = tla_lex::read(&model.flat).variables;
    let checker = ApalacheChecker {
        tools: with.tools,
        kept: None,
        memory: with.memory,
        // The flat module is whole: it reads no module a models manifest
        // imports (docs/adr/0220).
        formal: sources.path(),
        module: &staged.module,
        start: houdini::Start {
            gen: chosen.record.gen,
            variables: &variables,
            types: chosen.record.types.as_deref(),
        },
        actions: &chosen.record.actions,
        constants: staged.config,
    };
    let checked = [chosen.candidate.to_string()];
    match checker.ask(obligation, &checked) {
        Ok(answer) => Ok(ended(chosen.case, chosen.candidate, answer)),
        Err(err @ FormalError::OutOfMemory { .. }) => {
            Ok(Ended::unjudged(Outcome::OutOfMemory, err.to_string()))
        }
        Err(err) => Err(err),
    }
}

/// What Houdini's checker is asked of `chosen`: the base, or a step of its
/// action from a state that satisfies every candidate. None where its case
/// is no action of the model.
fn asked<'a>(chosen: &Chosen<'a>) -> Option<houdini::Obligation<'a>> {
    if chosen.case == INITIAL {
        return Some(houdini::Obligation::Base);
    }
    let action = chosen
        .record
        .actions
        .iter()
        .find(|action| action.name == chosen.case)?;
    Some(houdini::Obligation::Step {
        action,
        assumed: &chosen.record.invariant,
    })
}

/// The tool a discharge by the pinned Apalache is made by, as its pin names
/// it.
pub fn apalache_tool() -> Tool {
    let pins = toolchain::pinned();
    Tool {
        name: DISCHARGER.to_string(),
        version: pins.apalache.version.clone(),
        sha256: pins.apalache.sha256.clone(),
    }
}

/// The judgment of the obligation `name`, keyed `key`, that `ended`
/// concludes, made by `tool` and signed as record `sequence` of
/// `executor`, written by the judge of the generator whose sources have the
/// digest `generator`; none where the run reached no verdict.
pub fn judgment(
    generator: &str,
    name: &str,
    key: &str,
    ended: &Ended,
    tool: &Tool,
    executor: &str,
    sequence: u64,
) -> Option<Judgment> {
    Judgment::of(Run {
        generator,
        obligation: name,
        key,
        discharger: DISCHARGER,
        tool: tool.clone(),
        outcome: ended.outcome,
        detail: ended.detail.clone(),
        counts: BTreeMap::new(),
        bounds: None,
        output: ended.output.as_bytes(),
        executor,
        sequence,
    })
}

/// The signing key of an executor at `path`: its Ed25519 seed, 32 bytes in
/// lowercase hex, and a newline or none. Or `formal/declaration` where the
/// file holds anything else.
pub fn signing_key(path: &Path) -> Result<KeyPair, FormalError> {
    let shown = path.display().to_string();
    let refused = |problem: String| FormalError::Declaration {
        manifest: shown.clone(),
        problems: vec![problem],
    };
    let text =
        std::fs::read_to_string(path).map_err(|e| refused(format!("cannot be read: {e}")))?;
    let seed: [u8; 32] = sce_rust_crypto::bytes_of_hex(text.trim_end_matches('\n'))
        .filter(|_| {
            text.trim_end_matches('\n')
                .bytes()
                .all(|b| !b.is_ascii_uppercase())
        })
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or_else(|| {
            refused("holds no signing key: an Ed25519 seed, 32 bytes in lowercase hex".to_string())
        })?;
    Ok(KeyPair::from_seed(&seed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formal::attestation::{self, Executor, Executors, Found, Verdict, VERSION};
    use serde_json::Value;

    const KEY: &str = "5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d5d";
    const NAME: &str = "inductive:lamp.scxml:/scxml:TypeOK:Arrive";
    /// The generator whose judge writes the judgments of these tests.
    const WRITER: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    fn answer(status: i32, output: &str) -> apalache::Answer {
        apalache::Answer {
            status,
            signal: None,
            output: output.to_string(),
            given: tlc::Memory::of_total(4096),
        }
    }

    fn tool() -> Tool {
        Tool {
            name: DISCHARGER.to_string(),
            version: "0.47.2".to_string(),
            sha256: "c".repeat(64),
        }
    }

    fn pair() -> KeyPair {
        KeyPair::from_seed(&[21u8; 32])
    }

    /// Turns red if a violation is read as anything but a refutation that
    /// names the candidate and the step, if an answer that judged nothing,
    /// or a run a signal ended, is read as a verdict, or if what Apalache
    /// printed is not kept for the record's digest.
    #[test]
    fn apalaches_answer_is_the_outcome_of_the_run() {
        let holds = ended("Arrive", "TypeOK", answer(apalache::HOLDS, "NoError\n"));
        assert_eq!(holds.outcome, Outcome::Holds);
        assert_eq!((holds.detail, holds.why), (None, None));
        assert_eq!(holds.output, "NoError\n");
        let refuted = ended("Arrive", "TypeOK", answer(apalache::VIOLATED, "Error\n"));
        assert_eq!(refuted.outcome, Outcome::Refuted);
        let detail = refuted.detail.expect("a refutation says what refutes it");
        assert!(
            detail.contains("a step of Arrive") && detail.contains("TypeOK"),
            "{detail}"
        );
        let initial = ended(INITIAL, "TypeOK", answer(apalache::VIOLATED, ""));
        assert_eq!(
            initial.detail.as_deref(),
            Some("an initial state violates TypeOK")
        );
        let typed = ended("Arrive", "TypeOK", answer(120, "a type error"));
        assert_eq!(typed.outcome, Outcome::CouldNotRun);
        assert!(typed.why.is_some_and(|why| why.contains("120")));
        let signalled = ended("Arrive", "TypeOK", answer(apalache::ENDED_BY_SIGNAL, ""));
        assert_eq!(signalled.outcome, Outcome::OutOfMemory);
    }

    /// One run signed twice is one record, byte for byte; the judgment
    /// validates against its wire schema and is admitted by the judge's
    /// reader as the executor's; a run with no verdict writes none. Turns
    /// red if `judgment` keeps a record of a run that judged nothing, if it
    /// names another discharger, or if what it writes is not the schema's.
    #[test]
    fn a_judgment_is_written_once_for_one_run_and_read_back_as_written() {
        let refuted = ended("Arrive", "TypeOK", answer(apalache::VIOLATED, "Error\n"));
        let made = |sequence| {
            judgment(
                WRITER,
                NAME,
                KEY,
                &refuted,
                &tool(),
                "integrator-1",
                sequence,
            )
            .expect("a refutation is a verdict")
        };
        let first = attestation::attest(&made(4), &pair());
        let again = attestation::attest(&made(4), &pair());
        assert_eq!(
            serde_json::to_string(&first).expect("JSON"),
            serde_json::to_string(&again).expect("JSON")
        );
        let written = serde_json::to_value(made(4)).expect("a judgment is JSON");
        assert_eq!(written["discharger"], DISCHARGER);
        assert_eq!(written["verdict"], "refuted");
        let schema: Value = serde_json::from_str(include_str!(
            "../../../../../schemas/sce-discharge-judgment.v1.schema.json"
        ))
        .expect("the judgment schema is JSON");
        let validator = jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(&schema)
            .expect("the judgment schema compiles");
        if let Err(errors) = validator.validate(&written) {
            let shown: Vec<String> = errors.map(|e| e.to_string()).collect();
            panic!("the judgment written is not the schema's: {shown:?}");
        }
        let trust = Executors {
            v: VERSION,
            executors: vec![Executor {
                keyid: "integrator-1".to_string(),
                public_key: attestation::public_key_hex(&pair()),
                revoked_since: None,
                reason: None,
            }],
            revoked_tools: Vec::new(),
        };
        let text = serde_json::to_string(&first).expect("JSON");
        match attestation::admit("record", &text, KEY, &trust).expect("an attested record") {
            Found::Admitted(read) => {
                assert_eq!(*read, made(4));
                assert_eq!(read.verdict, Verdict::Refuted);
            }
            Found::Void(why) => panic!("void: {why}"),
        }
        let unjudged = ended("Arrive", "TypeOK", answer(255, ""));
        assert_eq!(
            judgment(WRITER, NAME, KEY, &unjudged, &tool(), "integrator-1", 5),
            None
        );
    }
}
