// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The diagnostic family of the formal judges (docs/adr/0146, D1), beside
//! `ForgeError`, `MeshError` and `CliError`: its variants map one to one to
//! the `formal/*` codes, under the stage `formal`.
//!
//! A judge prints one line per run and per problem of the declaration as it
//! goes, so a reader sees which ones; the diagnostic it leaves through is the
//! verdict of the whole manifest. The manifest's path rides `actual` and not
//! the record's key, so the same verdict on another checkout is the same
//! diagnostic.

use crate::forge::diagnostic::{
    Diagnostic, DiagnosticCode, DiagnosticPayload, SingleDiagnostic, Stage, ToDiagnostics,
};

/// Why a formal judge did not answer that its manifest holds.
#[derive(Debug, thiserror::Error)]
pub enum FormalError {
    /// The manifest is not as the tree is (`formal/declaration`): something it
    /// does not declare, something it declares that is not there, a part no run
    /// takes out, a property no run shows can fail, a key it does not know, or
    /// a text that is no manifest. Every problem is listed, in the order found.
    #[error("{manifest}: the declaration is not as the tree is: {}", problems.join("; "))]
    Declaration {
        manifest: String,
        problems: Vec<String>,
    },

    /// A run, a proof or a mutant answered otherwise than the manifest
    /// declares (`formal/verdict`). `failures` names each, with what it
    /// answered.
    #[error("{manifest}: {} of {runs} run(s) are not as declared: {}", failures.len(), failures.join("; "))]
    Verdict {
        manifest: String,
        runs: usize,
        failures: Vec<String>,
    },

    /// The judge could not run (`formal/tool-unavailable`): a pinned tool or
    /// its runtime is missing, or is not the one pinned, or TLC cannot read
    /// the model it is to run, which writes a literal past TLC's integers
    /// (docs/adr/0156, D17). No verdict about the manifest.
    #[error("{tool} is not available: {detail}")]
    ToolUnavailable { tool: String, detail: String },

    /// The tool ran out of the memory the judge gave it
    /// (`formal/tool-out-of-memory`), as `limit` says. The run ended before
    /// its search did, so there is no verdict about the manifest; the judge is
    /// given more with `--memory`.
    #[error(
        "{tool} ran out of the memory the judge gave it ({limit}), so the run judged \
         nothing: give the judge more with --memory"
    )]
    OutOfMemory { tool: String, limit: MemoryLimit },

    /// A tool ended without deciding (`formal/tool-undecided`;
    /// docs/adr/0217, D3): the judge's wall-clock guard ended its run, or a
    /// clock of its own ended a back end on an obligation that no count of
    /// work bounds. How long a run takes is a property of the machine it ran
    /// on, never of the proof, so neither is a verdict about the manifest.
    /// `undecided` names each module or obligation, with the clock that ended
    /// it.
    #[error(
        "{manifest}: {} thing(s) a clock ended undecided, which is no verdict: {}",
        undecided.len(),
        undecided.join("; ")
    )]
    Undecided {
        manifest: String,
        undecided: Vec<String>,
    },

    /// A commit changes what a formal check says beside what the check judges,
    /// or without naming its reason (`formal/isolation`; docs/adr/0115, D11).
    /// `range` is the ranges judged, and `commits` names each refused commit
    /// with the subject of its message, oldest first.
    #[error(
        "{range}: {} commit(s) change what a check says otherwise than by itself and for a \
         reason: {}",
        commits.len(),
        commits.join("; ")
    )]
    Isolation { range: String, commits: Vec<String> },

    /// A document carries constructs with no translation into its model over
    /// Appendix D (`formal/no-translation`; docs/adr/0115, D7), so
    /// `sce-codegen model` writes no model of it, never a model of part of it.
    /// `refusals` names each construct and where it is written, in the order
    /// found.
    #[error(
        "{document}: no model is written, since {} construct(s) have no translation into \
         Appendix D: {}",
        refusals.len(),
        refusals.join("; ")
    )]
    NoTranslation {
        document: String,
        refusals: Vec<String>,
    },

    /// A properties document states a property that says nothing it can be
    /// held to (`formal/property-refused`; docs/adr/0115, D15): an assumption
    /// about the machine itself, which can excuse the machine of anything, or
    /// a guarantee that reads nothing of the machine or holds though a part of
    /// it is made stronger, which passes for nothing. `refusals` names each
    /// property, by the `sce:req` token it states, and why, in the order found.
    #[error(
        "{document}: {} propert(y/ies) are refused for what they say: {}",
        refusals.len(),
        refusals.join("; ")
    )]
    PropertyRefused {
        document: String,
        refusals: Vec<String>,
    },

    /// A suite of a machine's paths runs none (`formal/no-paths`;
    /// docs/adr/0156, D16), as a check that cannot fail shows nothing: the
    /// selection came back empty, since the machine has no row or no path
    /// within the exploration takes one, or a lane replayed none of the
    /// suite's paths. `subject` is the properties document the paths were
    /// chosen for, or the directory of the suite replayed; `why` names each
    /// reason, in the order found.
    #[error("{subject}: no path is run: {}", why.join("; "))]
    NoPaths { subject: String, why: Vec<String> },
    /// A module of a theorem takes a formula on trust (`formal/proof-unsound`;
    /// docs/adr/0179, D4): an `OMITTED` step or proof, an `AXIOM`, or an
    /// `ASSUME` outside the module the theorem names for its assumptions. A
    /// proof that takes something on trust proves nothing, so it is refused
    /// before tlapm runs. `findings` names each, with its module and line.
    #[error(
        "{manifest}: {} thing(s) a proof takes on trust: {}",
        findings.len(),
        findings.join("; ")
    )]
    ProofUnsound {
        manifest: String,
        findings: Vec<String>,
    },

    /// tlapm left an obligation of a theorem unproved
    /// (`formal/proof-incomplete`; docs/adr/0179, D4): one it reports failed,
    /// one it did not attempt or did not finish, a proof missing or omitted, or
    /// a module it could not read. `failures` names each module, theorem and
    /// step.
    #[error(
        "{manifest}: {} obligation(s) of a theorem are not proved: {}",
        failures.len(),
        failures.join("; ")
    )]
    ProofIncomplete {
        manifest: String,
        failures: Vec<String>,
    },

    /// A simulation host's schedule whose door, read through
    /// `docs/formal/sim_schedule_inbox_service.json`, is not a behaviour of
    /// the promise `docs/formal/InboxService.tla`
    /// (`formal/schedule-not-a-behaviour`; docs/adr/0178, D7): a defect of the
    /// host, the generated world or the runtime, never a verdict about the
    /// documents. `schedules` names each schedule refused, and `refusals`
    /// says why of each, by the name of its file, in the order judged.
    #[error(
        "{}: not a behaviour of the promise their door is held to: {}",
        schedules.join(", "),
        refusals.join("; ")
    )]
    ScheduleNotABehaviour {
        schedules: Vec<String>,
        refusals: Vec<String>,
    },

    /// A body of a seam the rule refuses before any harness runs
    /// (`formal/seam-harness-incomplete`; docs/adr/0170, D5): a harness unwound
    /// to constant bounds would be no complete proof of it. `refusals` names
    /// each body, the place and the clause it breaks.
    #[error(
        "{manifest}: {} bod(y/ies) are refused before any harness runs, since a harness would \
         not prove them complete: {}",
        refusals.len(),
        refusals.join("; ")
    )]
    SeamHarnessIncomplete {
        manifest: String,
        refusals: Vec<String>,
    },

    /// A file of a downstream checkout the allowlist does not accept
    /// (`formal/allowlist`; docs/adr/0169, D13 and D14): a generated file
    /// whose bytes are not what the pinned generator writes, a seam's body that
    /// declares or calls what the generator did not write, a shared `static`,
    /// an exemption with no reason or that the list did not have before, or a
    /// file in a language the checker does not read. `refusals` names each
    /// file, by its path in the checkout, and why, in the order found.
    #[error(
        "{manifest}: {} thing(s) the allowlist does not accept: {}",
        refusals.len(),
        refusals.join("; ")
    )]
    Allowlist {
        manifest: String,
        refusals: Vec<String>,
    },

    /// A premise of a seams manifest no seam judges and no assumption names,
    /// where the run refuses one (`formal/premise-unjudged`; docs/adr/0238,
    /// D3): an act of a statechart's host, a host-run invocation, a seam
    /// imported with no implementation declared, or a C11 body admitted as
    /// called from one context at a time. `premises` says each, in the order
    /// found.
    #[error(
        "{manifest}: {} premise(s) no seam judges and no assumption names: {}",
        premises.len(),
        premises.join("; ")
    )]
    PremiseUnjudged {
        manifest: String,
        premises: Vec<String>,
    },

    /// A premise a seams manifest takes on trust that the base's does not
    /// (`formal/assumption-grew`; docs/adr/0238, D3): the list of assumptions
    /// only shrinks, as a grandfather list does. `assumptions` names each, in
    /// the order of the manifest.
    #[error(
        "{manifest}: {} premise(s) taken on trust that the base's manifest does not take: {}",
        assumptions.len(),
        assumptions.join("; ")
    )]
    AssumptionGrew {
        manifest: String,
        assumptions: Vec<String>,
    },

    /// An import of a models manifest that resolves to no manifest the judge
    /// may read (`formal/import-unresolved`; docs/adr/0220, D4): no file at
    /// the path it names, a file outside the folder the judge is confined to,
    /// which is answered in the same words, a text that is no models manifest,
    /// or a module it declares with no text beside it. `findings` names each,
    /// by the manifest that imports it and the path it names.
    #[error(
        "{manifest}: {} import(s) resolve to no models manifest the judge may read: {}",
        findings.len(),
        findings.join("; ")
    )]
    ImportUnresolved {
        manifest: String,
        findings: Vec<String>,
    },

    /// A module an import takes that the manifest it names does not declare
    /// as a model (`formal/import-undeclared`; docs/adr/0220, D4): only a
    /// module a manifest declares is judged by it, so only one is taken.
    #[error(
        "{manifest}: {} imported module(s) are not declared by the manifest they are taken \
         from: {}",
        findings.len(),
        findings.join("; ")
    )]
    ImportUndeclared {
        manifest: String,
        findings: Vec<String>,
    },

    /// A module name that an imported module and another module of the same
    /// judgement both hold (`formal/import-clash`; docs/adr/0220, D4): a
    /// module beside the manifest, one it declares, or one another import
    /// brings with another text. A run reads one module by a name, so two
    /// would leave which one it read to the order they were staged in.
    #[error(
        "{manifest}: {} module name(s) are held by an imported module and by another: {}",
        findings.len(),
        findings.join("; ")
    )]
    ImportClash {
        manifest: String,
        findings: Vec<String>,
    },

    /// An import that leads back to a manifest on the way to it
    /// (`formal/import-cycle`; docs/adr/0220, D4): each manifest's verdict
    /// would assume the other's, and an assumption that rests on itself
    /// proves nothing. `findings` names each circle, manifest by manifest.
    #[error(
        "{manifest}: {} import(s) lead back to a manifest on the way to them: {}",
        findings.len(),
        findings.join("; ")
    )]
    ImportCycle {
        manifest: String,
        findings: Vec<String>,
    },

    /// An import whose modules, or their declaration by their own manifest,
    /// are not those of the digest the manifest records
    /// (`formal/import-changed`; docs/adr/0220, D3 and D4): the counts the
    /// manifest records were measured over other modules, so none of them
    /// stands. The repair is to judge again with `--record` and read the diff.
    #[error(
        "{manifest}: {} import(s) changed since their digest was recorded, so nothing this \
         manifest records stands over them: {}",
        findings.len(),
        findings.join("; ")
    )]
    ImportChanged {
        manifest: String,
        findings: Vec<String>,
    },

    /// The hand-written manifests and the obligation manifest disagree
    /// (`formal/discharge-mismatch`; docs/adr/0169, D5): an obligation a
    /// person's proof or model discharges that no entry names, or an entry
    /// that discharges what the generator does not derive, what its own
    /// dischargers take, or that does not conclude. `manifests` names the
    /// manifests read, and `mismatches` each disagreement, in the order found.
    #[error(
        "{manifests}: {} disagreement(s) between the hand-written manifests and the obligations derived: {}",
        mismatches.len(),
        mismatches.join("; ")
    )]
    DischargeMismatch {
        manifests: String,
        mismatches: Vec<String>,
    },

    /// A grandfather list holds an entry its base's does not, outside the
    /// commit that introduces the derivation of its kind
    /// (`formal/grandfather-grew`; docs/adr/0169, D9): the list only
    /// shrinks. `entries` names each entry, in the order of the list.
    #[error(
        "{list}: {} entr(y/ies) the base's list does not have: {}",
        entries.len(),
        entries.join("; ")
    )]
    GrandfatherGrew { list: String, entries: Vec<String> },

    /// A grandfather list holds an entry whose obligation passes now, is
    /// derived no more, or is of another kind than it names
    /// (`formal/grandfather-stale`; docs/adr/0169, D9): the change that
    /// makes it pass takes it off. `entries` names each, in the order of the
    /// list.
    #[error(
        "{list}: {} stale entr(y/ies): {}",
        entries.len(),
        entries.join("; ")
    )]
    GrandfatherStale { list: String, entries: Vec<String> },

    /// A record of the integrator's namespace of the discharge cache that no
    /// executor of the integrator attests (`formal/discharge-unattested`;
    /// docs/adr/0169, D6): signed by a key the executors file does not name,
    /// signed more than once, or with a signature that does not verify. It is
    /// advice, never evidence. `problems` says how.
    #[error(
        "{record}: no executor of the integrator attests the record: {}",
        problems.join("; ")
    )]
    DischargeUnattested {
        record: String,
        problems: Vec<String>,
    },

    /// The base's generator derives, of the candidate's documents, an
    /// obligation the candidate's generator does not, and no commit that
    /// changes the deriver alone gives its reason (`formal/derivation-narrowed`;
    /// docs/adr/0169, D7 item 2). `obligations` names each.
    #[error(
        "{base}: {} obligation(s) the base's generator derives and the candidate's does not: {}",
        obligations.len(),
        obligations.join("; ")
    )]
    DerivationNarrowed {
        base: String,
        obligations: Vec<String>,
    },

    /// An obligation the candidate's generator derives has no passing
    /// discharge an executor of the integrator attests, under its key, and is
    /// not grandfathered (`formal/obligation-undischarged`; docs/adr/0169, D7
    /// item 1). `obligations` names each, with what its key holds.
    #[error(
        "{store}: {} obligation(s) with no passing discharge attested: {}",
        obligations.len(),
        obligations.join("; ")
    )]
    ObligationUndischarged {
        store: String,
        obligations: Vec<String>,
    },

    /// Every refusal of one judgment (docs/adr/0169, D7), so that no red is
    /// hidden behind another: one diagnostic each, in the order judged.
    #[error("{}", refusals.iter().map(ToString::to_string).collect::<Vec<_>>().join("\n"))]
    Judged { refusals: Vec<FormalError> },
}

/// The memory a judge gave a tool, as the tool was given it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryLimit {
    /// A Java virtual machine's (TLC, Apalache): `heap_mb` megabytes of heap
    /// and `direct_mb` off the heap.
    Jvm { heap_mb: u64, direct_mb: u64 },
    /// A Java virtual machine whose heap alone is bounded (Apalache, whose
    /// solver runs in its process off the heap): `heap_mb` megabytes.
    Heap { heap_mb: u64 },
    /// A process's and each it starts (tlapm and its back ends): `megabytes`
    /// of data each, the limit `ulimit -d` sets.
    Process { megabytes: u64 },
}

impl MemoryLimit {
    /// The arguments the tool was run with that set the limit, which a record
    /// carries as what was given.
    pub fn arguments(self) -> String {
        match self {
            MemoryLimit::Jvm { heap_mb, direct_mb } => {
                format!("-Xmx{heap_mb}m -XX:MaxDirectMemorySize={direct_mb}m")
            }
            MemoryLimit::Heap { heap_mb } => format!("-Xmx{heap_mb}m"),
            MemoryLimit::Process { megabytes } => format!("ulimit -d {}", megabytes * 1024),
        }
    }
}

impl std::fmt::Display for MemoryLimit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MemoryLimit::Jvm { heap_mb, direct_mb } => {
                write!(f, "{heap_mb} megabytes of heap, {direct_mb} off the heap")
            }
            MemoryLimit::Heap { heap_mb } => write!(f, "{heap_mb} megabytes of heap"),
            MemoryLimit::Process { megabytes } => {
                write!(f, "{megabytes} megabytes of data for each process")
            }
        }
    }
}

impl FormalError {
    /// The inputs were read and the answer is no, the class `SCE_ERROR_CONTRACT.md`
    /// §6 gives `check-trace`.
    pub const EXIT_ANSWER_NO: i32 = 1;

    /// The judge could not run for want of a tool: one is missing, or is not
    /// the one pinned (`formal/tool-unavailable`, `SCE_ERROR_CONTRACT.md`
    /// §6). Nothing was judged, as with the two below, and each has a status
    /// of its own since each asks another thing of who reads it: an install,
    /// more memory or a smaller question, more time or a bound of work.
    pub const EXIT_TOOL_UNAVAILABLE: i32 = 15;

    /// A tool ran and ran out of the memory the judge gave it
    /// (`formal/tool-out-of-memory`, `SCE_ERROR_CONTRACT.md` §6).
    pub const EXIT_TOOL_OUT_OF_MEMORY: i32 = 16;

    /// A tool ran and a clock ended it before it decided
    /// (`formal/tool-undecided`, `SCE_ERROR_CONTRACT.md` §6).
    pub const EXIT_TOOL_UNDECIDED: i32 = 17;

    /// A document has no model: the class `SCE_ERROR_CONTRACT.md` §6 gives a
    /// generator's refusal of a construct it does not lower (`generate/*`).
    pub const EXIT_NO_TRANSLATION: i32 = 7;
}

impl ToDiagnostics for FormalError {
    fn exit_code(&self) -> i32 {
        match self {
            FormalError::Declaration { .. }
            | FormalError::Verdict { .. }
            | FormalError::Isolation { .. }
            | FormalError::PropertyRefused { .. }
            | FormalError::NoPaths { .. }
            | FormalError::ProofUnsound { .. }
            | FormalError::ProofIncomplete { .. }
            | FormalError::ScheduleNotABehaviour { .. }
            | FormalError::SeamHarnessIncomplete { .. }
            | FormalError::Allowlist { .. }
            | FormalError::PremiseUnjudged { .. }
            | FormalError::AssumptionGrew { .. }
            | FormalError::ImportUnresolved { .. }
            | FormalError::ImportUndeclared { .. }
            | FormalError::ImportClash { .. }
            | FormalError::ImportCycle { .. }
            | FormalError::ImportChanged { .. }
            | FormalError::DischargeMismatch { .. }
            | FormalError::GrandfatherGrew { .. }
            | FormalError::GrandfatherStale { .. }
            | FormalError::DischargeUnattested { .. }
            | FormalError::DerivationNarrowed { .. }
            | FormalError::ObligationUndischarged { .. } => Self::EXIT_ANSWER_NO,
            FormalError::ToolUnavailable { .. } => Self::EXIT_TOOL_UNAVAILABLE,
            FormalError::OutOfMemory { .. } => Self::EXIT_TOOL_OUT_OF_MEMORY,
            FormalError::Undecided { .. } => Self::EXIT_TOOL_UNDECIDED,
            FormalError::Judged { refusals } => refusals
                .iter()
                .map(ToDiagnostics::exit_code)
                .max()
                .unwrap_or(Self::EXIT_ANSWER_NO),
            FormalError::NoTranslation { .. } => Self::EXIT_NO_TRANSLATION,
        }
    }

    fn to_diagnostics(&self) -> Vec<Diagnostic> {
        match self {
            FormalError::Judged { refusals } => refusals
                .iter()
                .flat_map(ToDiagnostics::to_diagnostics)
                .collect(),
            _ => vec![self.to_single_diagnostic()],
        }
    }
}

impl SingleDiagnostic for FormalError {
    fn diagnostic_payload(&self) -> DiagnosticPayload {
        let (code, key_fragments, actual) = match self {
            FormalError::Declaration { manifest, problems } => (
                DiagnosticCode::FormalDeclaration,
                problems.clone(),
                Some(manifest.clone()),
            ),
            FormalError::Verdict {
                manifest, failures, ..
            } => (
                DiagnosticCode::FormalVerdict,
                failures.clone(),
                Some(manifest.clone()),
            ),
            FormalError::Isolation { range, commits } => (
                DiagnosticCode::FormalIsolation,
                commits.clone(),
                Some(range.clone()),
            ),
            FormalError::ToolUnavailable { tool, detail } => (
                DiagnosticCode::FormalToolUnavailable,
                vec![tool.clone()],
                Some(detail.clone()),
            ),
            // The arguments the tool was given its memory by, as the judge
            // gave them: the record names no document, so the invocation is it.
            FormalError::OutOfMemory { tool, limit } => (
                DiagnosticCode::FormalToolOutOfMemory,
                vec![tool.clone()],
                Some(limit.arguments()),
            ),
            FormalError::Undecided {
                manifest,
                undecided,
            } => (
                DiagnosticCode::FormalToolUndecided,
                undecided.clone(),
                Some(manifest.clone()),
            ),
            FormalError::NoTranslation { document, refusals } => (
                DiagnosticCode::FormalNoTranslation,
                refusals.clone(),
                Some(document.clone()),
            ),
            FormalError::PropertyRefused { document, refusals } => (
                DiagnosticCode::FormalPropertyRefused,
                refusals.clone(),
                Some(document.clone()),
            ),
            FormalError::NoPaths { subject, why } => (
                DiagnosticCode::FormalNoPaths,
                why.clone(),
                Some(subject.clone()),
            ),
            FormalError::ProofUnsound { manifest, findings } => (
                DiagnosticCode::FormalProofUnsound,
                findings.clone(),
                Some(manifest.clone()),
            ),
            FormalError::ProofIncomplete { manifest, failures } => (
                DiagnosticCode::FormalProofIncomplete,
                failures.clone(),
                Some(manifest.clone()),
            ),
            // The schedules' paths ride `actual`; each refusal names its
            // schedule by the file's name, so the same refusal on another
            // checkout is the same diagnostic.
            FormalError::ScheduleNotABehaviour {
                schedules,
                refusals,
            } => (
                DiagnosticCode::FormalScheduleNotABehaviour,
                refusals.clone(),
                Some(schedules.join(", ")),
            ),
            FormalError::SeamHarnessIncomplete { manifest, refusals } => (
                DiagnosticCode::FormalSeamHarnessIncomplete,
                refusals.clone(),
                Some(manifest.clone()),
            ),
            FormalError::Allowlist { manifest, refusals } => (
                DiagnosticCode::FormalAllowlist,
                refusals.clone(),
                Some(manifest.clone()),
            ),
            FormalError::PremiseUnjudged { manifest, premises } => (
                DiagnosticCode::FormalPremiseUnjudged,
                premises.clone(),
                Some(manifest.clone()),
            ),
            FormalError::AssumptionGrew {
                manifest,
                assumptions,
            } => (
                DiagnosticCode::FormalAssumptionGrew,
                assumptions.clone(),
                Some(manifest.clone()),
            ),
            FormalError::ImportUnresolved { manifest, findings } => (
                DiagnosticCode::FormalImportUnresolved,
                findings.clone(),
                Some(manifest.clone()),
            ),
            FormalError::ImportUndeclared { manifest, findings } => (
                DiagnosticCode::FormalImportUndeclared,
                findings.clone(),
                Some(manifest.clone()),
            ),
            FormalError::ImportClash { manifest, findings } => (
                DiagnosticCode::FormalImportClash,
                findings.clone(),
                Some(manifest.clone()),
            ),
            FormalError::ImportCycle { manifest, findings } => (
                DiagnosticCode::FormalImportCycle,
                findings.clone(),
                Some(manifest.clone()),
            ),
            FormalError::ImportChanged { manifest, findings } => (
                DiagnosticCode::FormalImportChanged,
                findings.clone(),
                Some(manifest.clone()),
            ),
            FormalError::DischargeMismatch {
                manifests,
                mismatches,
            } => (
                DiagnosticCode::FormalDischargeMismatch,
                mismatches.clone(),
                Some(manifests.clone()),
            ),
            FormalError::GrandfatherGrew { list, entries } => (
                DiagnosticCode::FormalGrandfatherGrew,
                entries.clone(),
                Some(list.clone()),
            ),
            FormalError::GrandfatherStale { list, entries } => (
                DiagnosticCode::FormalGrandfatherStale,
                entries.clone(),
                Some(list.clone()),
            ),
            FormalError::DischargeUnattested { record, problems } => (
                DiagnosticCode::FormalDischargeUnattested,
                problems.clone(),
                Some(record.clone()),
            ),
            FormalError::DerivationNarrowed { base, obligations } => (
                DiagnosticCode::FormalDerivationNarrowed,
                obligations.clone(),
                Some(base.clone()),
            ),
            FormalError::ObligationUndischarged { store, obligations } => (
                DiagnosticCode::FormalObligationUndischarged,
                obligations.clone(),
                Some(store.clone()),
            ),
            // A judgment's single record is its first refusal's; every one
            // is a record of its own in `to_diagnostics`.
            FormalError::Judged { refusals } => match refusals.first() {
                Some(first) => return first.diagnostic_payload(),
                None => (
                    DiagnosticCode::FormalObligationUndischarged,
                    Vec::new(),
                    None,
                ),
            },
        };
        DiagnosticPayload {
            code,
            stage: Stage::Formal,
            expected: None,
            actual,
            fix: None,
            key_fragments,
        }
    }
}

#[cfg(test)]
mod tests {
    //! The records of this family, pinned beside its error: the tables of
    //! `forge::diagnostic` hold those of the families raised there and name
    //! `formal/` as raised above them (docs/adr/0245, D4).

    use std::collections::BTreeSet;

    use super::*;
    use crate::forge::diagnostic::ALL_DIAGNOSTIC_CODES;

    /// Who the records of these tests are written by: 64 hex digits, as a
    /// digest of sources is, and the digest of nothing.
    const WRITER: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    /// The wire line of `record`, written by [`WRITER`].
    fn line_of(record: &Diagnostic) -> String {
        serde_json::to_string(&record.written_by(WRITER)).expect("a record serializes")
    }

    /// One record of each `formal/*` code (docs/adr/0146, D1), without the
    /// stamp of its writer. The manifest's path rides `actual` and not the
    /// key, so these ids hold on any checkout.
    fn golden_records() -> Vec<(&'static str, FormalError, &'static str)> {
        vec![
            (
                "formal/declaration",
                FormalError::Declaration {
                    manifest: "docs/formal/models.json".into(),
                    problems: vec!["M: no run takes out Part".into()],
                },
                r#"{"v":1,"id":"fnv1a:fcddc97e4ccff2b9","code":"formal/declaration","stage":"formal","spec":"ADR 0146 D1","message":"docs/formal/models.json: the declaration is not as the tree is: M: no run takes out Part","actual":"docs/formal/models.json"}"#,
            ),
            (
                "formal/verdict",
                FormalError::Verdict {
                    manifest: "docs/formal/models.json".into(),
                    runs: 2,
                    failures: vec!["M.cfg: 6 distinct states, and the manifest records 7".into()],
                },
                r#"{"v":1,"id":"fnv1a:92602521c5854ebd","code":"formal/verdict","stage":"formal","spec":"ADR 0146 D1","message":"docs/formal/models.json: 1 of 2 run(s) are not as declared: M.cfg: 6 distinct states, and the manifest records 7","actual":"docs/formal/models.json"}"#,
            ),
            (
                "formal/tool-unavailable",
                FormalError::ToolUnavailable {
                    tool: "TLC".into(),
                    detail: "no TLC at /home/u/.cache/sce-formal/tla2tools-1.7.4.jar: sce-codegen formal install".into(),
                },
                r#"{"v":1,"id":"fnv1a:96a37a5b0ddc36d5","code":"formal/tool-unavailable","stage":"formal","spec":"ADR 0146 D1","message":"TLC is not available: no TLC at /home/u/.cache/sce-formal/tla2tools-1.7.4.jar: sce-codegen formal install","actual":"no TLC at /home/u/.cache/sce-formal/tla2tools-1.7.4.jar: sce-codegen formal install"}"#,
            ),
            (
                "formal/tool-out-of-memory",
                FormalError::OutOfMemory {
                    tool: "TLC".into(),
                    limit: MemoryLimit::Jvm {
                        heap_mb: 2458,
                        direct_mb: 1229,
                    },
                },
                r#"{"v":1,"id":"fnv1a:58884e64ff7b97f5","code":"formal/tool-out-of-memory","stage":"formal","spec":"ADR 0146 D1","message":"TLC ran out of the memory the judge gave it (2458 megabytes of heap, 1229 off the heap), so the run judged nothing: give the judge more with --memory","actual":"-Xmx2458m -XX:MaxDirectMemorySize=1229m"}"#,
            ),
            (
                "formal/tool-undecided",
                FormalError::Undecided {
                    manifest: "docs/formal/models.json".into(),
                    undecided: vec!["MProof: the guard ended tlapm after 14400 seconds, before it finished, so nothing of it is decided".into()],
                },
                r#"{"v":1,"id":"fnv1a:093c9567fd8129cf","code":"formal/tool-undecided","stage":"formal","spec":"ADR 0217 D3","message":"docs/formal/models.json: 1 thing(s) a clock ended undecided, which is no verdict: MProof: the guard ended tlapm after 14400 seconds, before it finished, so nothing of it is decided","actual":"docs/formal/models.json"}"#,
            ),
            (
                "formal/no-translation",
                FormalError::NoTranslation {
                    document: "test.scxml".into(),
                    refusals: vec!["the <onentry> of state `s0`: <log>, which has no translation".into()],
                },
                r#"{"v":1,"id":"fnv1a:5ccc6b7cf6690d46","code":"formal/no-translation","stage":"formal","spec":"ADR 0115 D7","message":"test.scxml: no model is written, since 1 construct(s) have no translation into Appendix D: the <onentry> of state `s0`: <log>, which has no translation","actual":"test.scxml"}"#,
            ),
            (
                "formal/isolation",
                FormalError::Isolation {
                    range: "1a2b3c4d5e6..4d5e6f7a8b9".into(),
                    commits: vec!["4d5e6f7a8b9 feat: Change a property with its model".into()],
                },
                r#"{"v":1,"id":"fnv1a:5408a9f493fb1cfd","code":"formal/isolation","stage":"formal","spec":"ADR 0115 D11","message":"1a2b3c4d5e6..4d5e6f7a8b9: 1 commit(s) change what a check says otherwise than by itself and for a reason: 4d5e6f7a8b9 feat: Change a property with its model","actual":"1a2b3c4d5e6..4d5e6f7a8b9"}"#,
            ),
            (
                "formal/property-refused",
                FormalError::PropertyRefused {
                    document: "p.scxml".into(),
                    refusals: vec!["`REQ-1` (<sce:always>): an assumption about the machine itself: it reads In('s0'), and an assumption is of what the environment does, the event that comes (_event.name), never of what the machine decides".into()],
                },
                r#"{"v":1,"id":"fnv1a:c1f0189123ca6da2","code":"formal/property-refused","stage":"formal","spec":"ADR 0115 D15","message":"p.scxml: 1 propert(y/ies) are refused for what they say: `REQ-1` (<sce:always>): an assumption about the machine itself: it reads In('s0'), and an assumption is of what the environment does, the event that comes (_event.name), never of what the machine decides","actual":"p.scxml"}"#,
            ),
            (
                "formal/no-paths",
                FormalError::NoPaths {
                    subject: "turnstile_properties.scxml".into(),
                    why: vec!["the machine has no written transition, so no row is a goal".into()],
                },
                r#"{"v":1,"id":"fnv1a:0ae74e939c75149d","code":"formal/no-paths","stage":"formal","spec":"ADR 0156 D16","message":"turnstile_properties.scxml: no path is run: the machine has no written transition, so no row is a goal","actual":"turnstile_properties.scxml"}"#,
            ),
            (
                "formal/proof-unsound",
                FormalError::ProofUnsound {
                    manifest: "docs/formal/models.json".into(),
                    findings: vec!["MutexLemmas.tla:7: OMITTED".into()],
                },
                r#"{"v":1,"id":"fnv1a:fe332824c262ad92","code":"formal/proof-unsound","stage":"formal","spec":"ADR 0179 D4","message":"docs/formal/models.json: 1 thing(s) a proof takes on trust: MutexLemmas.tla:7: OMITTED","actual":"docs/formal/models.json"}"#,
            ),
            (
                "formal/proof-incomplete",
                FormalError::ProofIncomplete {
                    manifest: "docs/formal/models.json".into(),
                    failures: vec!["MutexProofStepAcquire, theorem StepAcquire, step <1>2 (line 12): failed".into()],
                },
                r#"{"v":1,"id":"fnv1a:0539e2f96d328ef3","code":"formal/proof-incomplete","stage":"formal","spec":"ADR 0179 D4","message":"docs/formal/models.json: 1 obligation(s) of a theorem are not proved: MutexProofStepAcquire, theorem StepAcquire, step <1>2 (line 12): failed","actual":"docs/formal/models.json"}"#,
            ),
            (
                "formal/schedule-not-a-behaviour",
                FormalError::ScheduleNotABehaviour {
                    schedules: vec!["uniform_seed_0.schedule.json".into()],
                    refusals: vec![
                        "uniform_seed_0.schedule.json: entry 9: actor 3 decides the post of input 4, which it has not begun".into(),
                    ],
                },
                r#"{"v":1,"id":"fnv1a:ce9829932e2fa6e8","code":"formal/schedule-not-a-behaviour","stage":"formal","spec":"ADR 0178 D7","message":"uniform_seed_0.schedule.json: not a behaviour of the promise their door is held to: uniform_seed_0.schedule.json: entry 9: actor 3 decides the post of input 4, which it has not begun","actual":"uniform_seed_0.schedule.json"}"#,
            ),
            (
                "formal/seam-harness-incomplete",
                FormalError::SeamHarnessIncomplete {
                    manifest: "docs/formal/seams.json".into(),
                    refusals: vec!["link_tx_bodies.rs: BlockingLinkTx: clause 2: the operation `tx` holds a `loop`, which has no constant bound".into()],
                },
                r#"{"v":1,"id":"fnv1a:5a2c92de0ebcb36d","code":"formal/seam-harness-incomplete","stage":"formal","spec":"ADR 0170 D5","message":"docs/formal/seams.json: 1 bod(y/ies) are refused before any harness runs, since a harness would not prove them complete: link_tx_bodies.rs: BlockingLinkTx: clause 2: the operation `tx` holds a `loop`, which has no constant bound","actual":"docs/formal/seams.json"}"#,
            ),
            (
                "formal/allowlist",
                FormalError::Allowlist {
                    manifest: "formal-allowlist.json".into(),
                    refusals: vec!["bodies/src/generated/lamp.rs: the generated file is not what the pinned generator writes".into()],
                },
                r#"{"v":1,"id":"fnv1a:2a92b480cce4c618","code":"formal/allowlist","stage":"formal","spec":"ADR 0169 D14","message":"formal-allowlist.json: 1 thing(s) the allowlist does not accept: bodies/src/generated/lamp.rs: the generated file is not what the pinned generator writes","actual":"formal-allowlist.json"}"#,
            ),
            (
                "formal/import-unresolved",
                FormalError::ImportUnresolved {
                    manifest: "formal/models.json".into(),
                    findings: vec!["formal/models.json imports ../../service/formal/models.json: not read: No such file or directory (os error 2)".into()],
                },
                r#"{"v":1,"id":"fnv1a:c2ffdc780196163c","code":"formal/import-unresolved","stage":"formal","spec":"ADR 0220 D4","message":"formal/models.json: 1 import(s) resolve to no models manifest the judge may read: formal/models.json imports ../../service/formal/models.json: not read: No such file or directory (os error 2)","actual":"formal/models.json"}"#,
            ),
            (
                "formal/import-undeclared",
                FormalError::ImportUndeclared {
                    manifest: "formal/models.json".into(),
                    findings: vec!["formal/models.json imports ../../service/formal/models.json: takes Channel, which it does not declare".into()],
                },
                r#"{"v":1,"id":"fnv1a:93b6d62db329aa99","code":"formal/import-undeclared","stage":"formal","spec":"ADR 0220 D4","message":"formal/models.json: 1 imported module(s) are not declared by the manifest they are taken from: formal/models.json imports ../../service/formal/models.json: takes Channel, which it does not declare","actual":"formal/models.json"}"#,
            ),
            (
                "formal/import-clash",
                FormalError::ImportClash {
                    manifest: "formal/models.json".into(),
                    findings: vec!["Service.tla: brought by ../../service/formal/models.json, and beside formal/models.json".into()],
                },
                r#"{"v":1,"id":"fnv1a:67d8d8739ef8cb6b","code":"formal/import-clash","stage":"formal","spec":"ADR 0220 D4","message":"formal/models.json: 1 module name(s) are held by an imported module and by another: Service.tla: brought by ../../service/formal/models.json, and beside formal/models.json","actual":"formal/models.json"}"#,
            ),
            (
                "formal/import-cycle",
                FormalError::ImportCycle {
                    manifest: "formal/models.json".into(),
                    findings: vec!["formal/models.json imports ../../service/formal/models.json, which imports formal/models.json".into()],
                },
                r#"{"v":1,"id":"fnv1a:421443c73bc6dce0","code":"formal/import-cycle","stage":"formal","spec":"ADR 0220 D4","message":"formal/models.json: 1 import(s) lead back to a manifest on the way to them: formal/models.json imports ../../service/formal/models.json, which imports formal/models.json","actual":"formal/models.json"}"#,
            ),
            (
                "formal/import-changed",
                FormalError::ImportChanged {
                    manifest: "formal/models.json".into(),
                    findings: vec!["../../service/formal/models.json: sha256 0123456789ab recorded, and its modules now give 89abcdef0123".into()],
                },
                r#"{"v":1,"id":"fnv1a:8f6d98ff6aec749f","code":"formal/import-changed","stage":"formal","spec":"ADR 0220 D4","message":"formal/models.json: 1 import(s) changed since their digest was recorded, so nothing this manifest records stands over them: ../../service/formal/models.json: sha256 0123456789ab recorded, and its modules now give 89abcdef0123","actual":"formal/models.json"}"#,
            ),
            (
                "formal/discharge-mismatch",
                FormalError::DischargeMismatch {
                    manifests: "docs/formal/models.json".into(),
                    mismatches: vec!["docs/formal/models.json: CausalLayer.cfg of CausalLayer discharges property:deploy.yaml:/gone:CausalLayer:CausalLayer, which the generator does not derive".into()],
                },
                r#"{"v":1,"id":"fnv1a:549dd44c89c96329","code":"formal/discharge-mismatch","stage":"formal","spec":"ADR 0169 D5","message":"docs/formal/models.json: 1 disagreement(s) between the hand-written manifests and the obligations derived: docs/formal/models.json: CausalLayer.cfg of CausalLayer discharges property:deploy.yaml:/gone:CausalLayer:CausalLayer, which the generator does not derive","actual":"docs/formal/models.json"}"#,
            ),
            (
                "formal/grandfather-grew",
                FormalError::GrandfatherGrew {
                    list: "docs/formal/grandfathered.json".into(),
                    entries: vec!["inductive:lamp.scxml:/scxml:Safe:On: grandfathered here and not at the base, and the derivation of inductive is not introduced here: the list only shrinks".into()],
                },
                r#"{"v":1,"id":"fnv1a:1e12efcbf0cbea49","code":"formal/grandfather-grew","stage":"formal","spec":"ADR 0169 D9","message":"docs/formal/grandfathered.json: 1 entr(y/ies) the base's list does not have: inductive:lamp.scxml:/scxml:Safe:On: grandfathered here and not at the base, and the derivation of inductive is not introduced here: the list only shrinks","actual":"docs/formal/grandfathered.json"}"#,
            ),
            (
                "formal/grandfather-stale",
                FormalError::GrandfatherStale {
                    list: "docs/formal/grandfathered.json".into(),
                    entries: vec!["inductive:lamp.scxml:/scxml:Safe:On: grandfathered, and it passes now: take it off the list".into()],
                },
                r#"{"v":1,"id":"fnv1a:e89d3decaaa1add9","code":"formal/grandfather-stale","stage":"formal","spec":"ADR 0169 D9","message":"docs/formal/grandfathered.json: 1 stale entr(y/ies): inductive:lamp.scxml:/scxml:Safe:On: grandfathered, and it passes now: take it off the list","actual":"docs/formal/grandfathered.json"}"#,
            ),
            (
                "formal/discharge-unattested",
                FormalError::DischargeUnattested {
                    record: "/cache/judged/4c/4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c.json".into(),
                    problems: vec![r#"is signed by "laptop", which is no executor of the integrator: a record it signs is advice, never evidence"#.into()],
                },
                r#"{"v":1,"id":"fnv1a:4654ec09ce2c0af0","code":"formal/discharge-unattested","stage":"formal","spec":"ADR 0169 D6","message":"/cache/judged/4c/4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c.json: no executor of the integrator attests the record: is signed by \"laptop\", which is no executor of the integrator: a record it signs is advice, never evidence","actual":"/cache/judged/4c/4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c.json"}"#,
            ),
            (
                "formal/derivation-narrowed",
                FormalError::DerivationNarrowed {
                    base: "base-obligations.json".into(),
                    obligations: vec!["inductive:lamp.scxml:/scxml:Safe:On".into()],
                },
                r#"{"v":1,"id":"fnv1a:216ac2da17a6f9ed","code":"formal/derivation-narrowed","stage":"formal","spec":"ADR 0169 D7","message":"base-obligations.json: 1 obligation(s) the base's generator derives and the candidate's does not: inductive:lamp.scxml:/scxml:Safe:On","actual":"base-obligations.json"}"#,
            ),
            (
                "formal/obligation-undischarged",
                FormalError::ObligationUndischarged {
                    store: "/cache".into(),
                    obligations: vec!["inductive:lamp.scxml:/scxml:Safe:On: no record under its key".into()],
                },
                r#"{"v":1,"id":"fnv1a:de1cdbfc524c75b8","code":"formal/obligation-undischarged","stage":"formal","spec":"ADR 0169 D7","message":"/cache: 1 obligation(s) with no passing discharge attested: inductive:lamp.scxml:/scxml:Safe:On: no record under its key","actual":"/cache"}"#,
            ),
            (
                "formal/premise-unjudged",
                FormalError::PremiseUnjudged {
                    manifest: "docs/formal/seams.json".into(),
                    premises: vec![r#"charts/acting.scxml: <sce:action name="notify"> in the state waiting: a host operation no seam covers"#.into()],
                },
                r#"{"v":1,"id":"fnv1a:12c056bf127eb9af","code":"formal/premise-unjudged","stage":"formal","spec":"ADR 0238 D3","message":"docs/formal/seams.json: 1 premise(s) no seam judges and no assumption names: charts/acting.scxml: <sce:action name=\"notify\"> in the state waiting: a host operation no seam covers","actual":"docs/formal/seams.json"}"#,
            ),
            (
                "formal/assumption-grew",
                FormalError::AssumptionGrew {
                    manifest: "docs/formal/seams.json".into(),
                    assumptions: vec!["charts/acting.scxml: the act notify: assumed here (the host logs it) and not at the base: the list of assumptions only shrinks".into()],
                },
                r#"{"v":1,"id":"fnv1a:b694b853c3c541c0","code":"formal/assumption-grew","stage":"formal","spec":"ADR 0238 D3","message":"docs/formal/seams.json: 1 premise(s) taken on trust that the base's manifest does not take: charts/acting.scxml: the act notify: assumed here (the host logs it) and not at the base: the list of assumptions only shrinks","actual":"docs/formal/seams.json"}"#,
            ),
        ]
    }

    /// A consumer that keeps a record by its `id` meets the same bytes for the
    /// same failure. Turns red if a byte of a record moves, or if a
    /// `formal/*` code of the closed list has no record here.
    #[test]
    fn every_formal_code_has_a_record_pinned_to_the_byte() {
        let stamp = format!(",\"generator\":\"{WRITER}\"");
        let mut drifted = Vec::new();
        let mut covered = BTreeSet::new();
        for (label, error, golden) in golden_records() {
            let record = error.to_single_diagnostic();
            covered.insert(record.code.as_str());
            let line = line_of(&record);
            let (before, after) = line
                .split_once(&stamp)
                .unwrap_or_else(|| panic!("{label}: the record names no writer: {line}"));
            let actual = format!("{before}{after}");
            if actual != golden {
                drifted.push(format!(
                    "\n[{label}]\nexpected: {golden}\n  actual: {actual}"
                ));
            }
        }
        assert!(
            drifted.is_empty(),
            "records moved:{}\n\nIf this change is intentional, update the table AND bump \
             SCHEMA_VERSION if the shape changed.",
            drifted.concat()
        );
        let codes: BTreeSet<&str> = ALL_DIAGNOSTIC_CODES
            .iter()
            .map(DiagnosticCode::as_str)
            .filter(|code| code.starts_with("formal/"))
            .collect();
        assert_eq!(
            covered, codes,
            "a `formal/*` code with no record here, or a record of another family"
        );
    }

    /// What the catalog of SCE_ERROR_CONTRACT.md §5.4 lists of a code it takes
    /// from the closed list alone, so each record is held to it here: the
    /// stage, the anchor of its code, and no repair, nor the candidates one
    /// would name. Its message is what the command line prints. Turns red if a
    /// record of this family comes to carry a repair: the catalog has to be
    /// told of it (`RAISED_ABOVE` in `forge::diagnostic`).
    #[test]
    fn every_formal_record_is_as_the_catalog_lists_its_code() {
        for (label, error, _) in golden_records() {
            let record = error.to_single_diagnostic();
            assert_eq!(record.message, error.to_string(), "{label}");
            assert!(
                matches!(record.stage, Stage::Formal),
                "{label}: {:?}",
                record.stage
            );
            assert_eq!(record.spec, record.code.spec_anchor(), "{label}");
            assert!(record.fix.is_none(), "{label}: {:?}", record.fix);
            assert!(record.expected.is_none(), "{label}: {:?}", record.expected);
        }
    }

    /// Turns red if a record of this family is not one the published schema
    /// takes: a field it does not know, a code it does not list.
    #[test]
    fn every_formal_record_validates_against_the_wire_schema() {
        let schema: serde_json::Value = serde_json::from_str(include_str!(
            "../../../../../schemas/sce-diagnostic.v1.schema.json"
        ))
        .expect("the schema is JSON");
        let validator = jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(&schema)
            .expect("the schema compiles as draft-07");
        for (label, error, _) in golden_records() {
            let line = line_of(&error.to_single_diagnostic());
            let record: serde_json::Value = serde_json::from_str(&line).expect("a record is JSON");
            let refused: Vec<String> = match validator.validate(&record) {
                Ok(()) => Vec::new(),
                Err(errors) => errors.map(|refusal| refusal.to_string()).collect(),
            };
            assert!(refused.is_empty(), "{label}: {refused:?}\n{line}");
        }
    }
}
