// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The integrator's namespace of the discharge cache (docs/adr/0169, D6 and
//! the settlement of its open question 4): the judgment of one obligation by
//! one executor of the integrator, kept under the obligation's key and signed
//! by that executor, the only records a judge reads as evidence.
//!
//! A record is an in-toto statement (`https://in-toto.io/Statement/v1`) whose
//! subject is the obligation, by its name and its key, and whose predicate is
//! the judgment (`schemas/sce-discharge-judgment.v1.schema.json`), in a DSSE
//! envelope signed once with Ed25519 by the executor that wrote it. The keys
//! of the executors, and what is revoked, are committed beside the manifests
//! (`docs/formal/executors.json`, `schemas/sce-formal-executors.v1.schema.json`):
//!
//! - a record signed by a key the file does not name, a developer's machine
//!   included, or whose signature does not verify, is refused as
//!   `formal/discharge-unattested`: it is advice, never evidence;
//! - a record made by a tool whose digest is revoked, or signed by an executor
//!   at or after the sequence its key is revoked from, is void: the obligation
//!   has no record and is discharged again;
//! - a result that is no verdict (a timeout, a tool out of memory, one that
//!   could not run) is never a record ([`Judgment::of`]);
//! - a bounded discharger's verdict names the bounds it holds within, and an
//!   unbounded one's names none (docs/adr/0169, D15);
//! - the judge recomputes every record of a tool digest it has not judged
//!   before, and otherwise one record in [`SAMPLE_RATE`], drawn from the
//!   judgment's seed and the record's key ([`to_recompute`]). A recomputation
//!   that disagrees revokes the tool's digest, which the owner writes into the
//!   file in the change that says why.
//!
//! Nothing here runs a discharger or holds a signing key: the integrator's
//! executors do, on its hosts. This is the format, its signature and its
//! reading, written once for both.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use base64ct::{Base64, Encoding};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

pub use sce_rust_crypto::ed25519::KeyPair;

use super::discharge::{Store, Tool};
use super::FormalError;

/// The judgment's stability (`SCE_WIRE_CONTRACTS.md`), which the header of
/// `schemas/sce-discharge-judgment.v1.schema.json` repeats.
pub const JUDGMENT_SCHEMA_STATUS: &str = "pre-release";

/// The executors file's stability, which the header of
/// `schemas/sce-formal-executors.v1.schema.json` repeats.
pub const EXECUTORS_SCHEMA_STATUS: &str = "pre-release";

/// What a judgment says it is.
pub const JUDGMENT: &str = "sce-discharge-judgment";

/// The version of the judgment and of the executors file this judge writes
/// and reads.
pub const VERSION: u32 = 1;

/// The namespace of the store the integrator's executors write.
pub const JUDGED: &str = "judged";

/// Where this repository keeps the keys of the integrator's executors and
/// what is revoked, from the work tree's root.
pub const DEFAULT_EXECUTORS: &str = "docs/formal/executors.json";

/// The type of an envelope's payload: an in-toto statement.
pub const PAYLOAD_TYPE: &str = "application/vnd.in-toto+json";

/// The type of the statement.
pub const STATEMENT_TYPE: &str = "https://in-toto.io/Statement/v1";

/// The type of its predicate: the judgment, named by its schema.
pub const PREDICATE_TYPE: &str =
    "https://github.com/newmassrael/scxml-core-engine/blob/main/schemas/sce-discharge-judgment.v1.schema.json";

/// The name a subject's digest is given under: the obligation's key.
pub const KEY_DIGEST: &str = "sce-discharge-key";

/// One record in this many is recomputed by a judgment, but for a tool digest
/// not judged before, whose records are recomputed every one.
pub const SAMPLE_RATE: u32 = 32;

/// The dischargers whose verdict holds within the bounds of an exploration,
/// and names them (docs/adr/0169, D15): TLC's states and depth, Kani's and
/// CBMC's unwinding.
pub const BOUNDED: &[&str] = &["tlc", "kani", "cbmc"];

/// What a discharge concluded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    /// Every case of the obligation holds.
    Holds,
    /// A case does not, which `detail` names.
    Refuted,
}

/// How a run of a discharger ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Holds,
    Refuted,
    /// The run was cut short by its time.
    Timeout,
    /// The tool ran out of the memory it was given.
    OutOfMemory,
    /// The tool could not run.
    CouldNotRun,
}

impl Outcome {
    /// The verdict, where the run reached one.
    pub fn verdict(self) -> Option<Verdict> {
        match self {
            Outcome::Holds => Some(Verdict::Holds),
            Outcome::Refuted => Some(Verdict::Refuted),
            Outcome::Timeout | Outcome::OutOfMemory | Outcome::CouldNotRun => None,
        }
    }
}

/// The judgment of one obligation by one executor
/// (`schemas/sce-discharge-judgment.v1.schema.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Judgment {
    pub judgment: String,
    pub v: u32,
    /// The digest of the sources of the judge that discharged it.
    pub generator: String,
    /// The obligation, by its name.
    pub obligation: String,
    /// Its key, the digest of everything its discharge is a function of.
    pub key: String,
    /// The discharger the obligation manifest names, that ran.
    pub discharger: String,
    pub tool: Tool,
    pub verdict: Verdict,
    /// What refuted it, where it is refuted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// The counts the tool reported, by what they count.
    pub counts: BTreeMap<String, u64>,
    /// The bounds a bounded discharger explored within, by their names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bounds: Option<BTreeMap<String, u64>>,
    /// The sha256 of what the tool printed.
    pub output_sha256: String,
    /// The host it ran on, where its name could be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ran_on: Option<String>,
    /// The executor that signs it, by the key id the executors file gives.
    pub executor: String,
    /// The executor's count of the records it signed, this one's place in it.
    pub sequence: u64,
}

/// A run of a discharger, as its executor saw it end.
#[derive(Debug, Clone)]
pub struct Run<'a> {
    /// The digest of the sources of the generator whose judge ran it.
    pub generator: &'a str,
    pub obligation: &'a str,
    pub key: &'a str,
    pub discharger: &'a str,
    pub tool: Tool,
    pub outcome: Outcome,
    pub detail: Option<String>,
    pub counts: BTreeMap<String, u64>,
    pub bounds: Option<BTreeMap<String, u64>>,
    pub output: &'a [u8],
    pub executor: &'a str,
    pub sequence: u64,
}

impl Judgment {
    /// The judgment of `run`, or none where the run reached no verdict: a
    /// timeout is never a record.
    pub fn of(run: Run<'_>) -> Option<Self> {
        let verdict = run.outcome.verdict()?;
        Some(Self {
            judgment: JUDGMENT.to_string(),
            v: VERSION,
            generator: run.generator.to_string(),
            obligation: run.obligation.to_string(),
            key: run.key.to_string(),
            discharger: run.discharger.to_string(),
            tool: run.tool,
            verdict,
            detail: run.detail,
            counts: run.counts,
            bounds: run.bounds,
            output_sha256: super::discharge::sha256_hex(run.output),
            ran_on: super::discharge::host_name(),
            executor: run.executor.to_string(),
            sequence: run.sequence,
        })
    }

    /// Every way it is not a judgment this judge reads: another version, a
    /// key that is no sha256, a refutation that does not say what refutes
    /// it, a bounded discharger's verdict that names no bounds, or an
    /// unbounded one's that names some.
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        if self.judgment != JUDGMENT || self.v != VERSION {
            problems.push(format!(
                "is no judgment this judge reads (\"judgment\": \"{JUDGMENT}\", \"v\": {VERSION})"
            ));
        }
        if !is_sha256(&self.key) {
            problems.push(format!("{:?} is no key: a lowercase sha256", self.key));
        }
        if self.verdict == Verdict::Refuted
            && self.detail.as_deref().is_none_or(|d| d.trim().is_empty())
        {
            problems.push("a refutation says what refutes it (\"detail\")".to_string());
        }
        let bounded = BOUNDED.contains(&self.discharger.as_str());
        match &self.bounds {
            Some(bounds) if !bounded => problems.push(format!(
                "{} explores no bounds, and the judgment names {}",
                self.discharger,
                shown_bounds(bounds)
            )),
            None if bounded => problems.push(format!(
                "{} holds within the bounds it explored, and the judgment names none",
                self.discharger
            )),
            Some(bounds) if bounds.is_empty() => problems.push(format!(
                "{} names its bounds, at least one",
                self.discharger
            )),
            _ => {}
        }
        problems
    }

    /// What it concludes, as a judgment reports it: `holds`, `holds within
    /// <bounds>`, or `refuted: <detail>`.
    pub fn concluded(&self) -> String {
        match (self.verdict, &self.bounds) {
            (Verdict::Holds, Some(bounds)) => format!("holds within {}", shown_bounds(bounds)),
            (Verdict::Holds, None) => "holds".to_string(),
            (Verdict::Refuted, _) => {
                format!("refuted: {}", self.detail.as_deref().unwrap_or_default())
            }
        }
    }
}

/// `bounds` as `name=value`, in the order of their names.
fn shown_bounds(bounds: &BTreeMap<String, u64>) -> String {
    let shown: Vec<String> = bounds
        .iter()
        .map(|(name, value)| format!("{name}={value}"))
        .collect();
    shown.join(", ")
}

/// Whether `text` is a sha256 in lowercase hex.
fn is_sha256(text: &str) -> bool {
    text.len() == 64
        && text
            .chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

/// A DSSE envelope: the statement, and the signature over it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Envelope {
    #[serde(rename = "payloadType")]
    pub payload_type: String,
    /// The statement's bytes, in base64.
    pub payload: String,
    pub signatures: Vec<Signature>,
}

/// One signature of an envelope.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Signature {
    pub keyid: String,
    /// The Ed25519 signature of the envelope's pre-authentication encoding,
    /// in base64.
    pub sig: String,
}

/// DSSE's pre-authentication encoding of `body` of `payload_type`: what is
/// signed, so that a payload is never read as another type.
fn pae(payload_type: &str, body: &[u8]) -> Vec<u8> {
    let mut encoded = format!(
        "DSSEv1 {} {payload_type} {} ",
        payload_type.len(),
        body.len()
    )
    .into_bytes();
    encoded.extend_from_slice(body);
    encoded
}

/// The statement of `judgment`.
fn statement(judgment: &Judgment) -> Value {
    serde_json::json!({
        "_type": STATEMENT_TYPE,
        "subject": [{"name": judgment.obligation, "digest": {KEY_DIGEST: judgment.key}}],
        "predicateType": PREDICATE_TYPE,
        "predicate": judgment,
    })
}

/// `judgment`, signed by `pair`, the key of the executor it names.
pub fn attest(judgment: &Judgment, pair: &KeyPair) -> Envelope {
    let body = serde_json::to_vec(&statement(judgment)).expect("a statement is JSON");
    let sig = pair.sign(&pae(PAYLOAD_TYPE, &body));
    Envelope {
        payload_type: PAYLOAD_TYPE.to_string(),
        payload: Base64::encode_string(&body),
        signatures: vec![Signature {
            keyid: judgment.executor.clone(),
            sig: Base64::encode_string(&sig),
        }],
    }
}

/// The lowercase hex of `pair`'s public key, as the executors file names it.
pub fn public_key_hex(pair: &KeyPair) -> String {
    sce_rust_crypto::hex(&pair.public_key())
}

/// The keys of the integrator's executors, and what is revoked
/// (`schemas/sce-formal-executors.v1.schema.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Executors {
    pub v: u32,
    pub executors: Vec<Executor>,
    /// The tools found unsound, by their digests: every record one made is
    /// void.
    pub revoked_tools: Vec<RevokedTool>,
}

/// One executor of the integrator.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Executor {
    pub keyid: String,
    /// Its Ed25519 public key, in lowercase hex.
    pub public_key: String,
    /// The first of its records that is void, where a recomputation
    /// disagreed: every record it signed from there on.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revoked_since: Option<u64>,
    /// Why it is revoked, where it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

/// A tool found unsound.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RevokedTool {
    /// The sha256 its pin admitted it by.
    pub sha256: String,
    pub reason: String,
}

impl Executors {
    /// The public key of `keyid`, where an executor has it.
    fn key_of(&self, keyid: &str) -> Option<(&Executor, [u8; 32])> {
        let executor = self.executors.iter().find(|e| e.keyid == keyid)?;
        let bytes = sce_rust_crypto::bytes_of_hex(&executor.public_key)?;
        Some((executor, bytes.try_into().ok()?))
    }
}

/// The executors file `text` holds, or every problem with it.
pub fn parse_executors(text: &str) -> Result<Executors, Vec<String>> {
    let read: Executors =
        serde_json::from_str(text).map_err(|e| vec![format!("is no executors file: {e}")])?;
    let mut problems = Vec::new();
    if read.v != VERSION {
        problems.push(format!(
            "the file is of version {}, and this judge reads version {VERSION}",
            read.v
        ));
    }
    let mut keyids = BTreeSet::new();
    for executor in &read.executors {
        if executor.keyid.trim().is_empty() || !keyids.insert(executor.keyid.as_str()) {
            problems.push(format!(
                "{:?}: an executor has a key id of its own",
                executor.keyid
            ));
        }
        let key = sce_rust_crypto::bytes_of_hex(&executor.public_key);
        if !is_sha256(&executor.public_key) || key.is_none() {
            problems.push(format!(
                "{}: a public key is 32 bytes in lowercase hex",
                executor.keyid
            ));
        }
        let reason = executor
            .reason
            .as_deref()
            .is_some_and(|r| !r.trim().is_empty());
        if executor.revoked_since.is_some() != reason {
            problems.push(format!(
                "{}: a revocation names the record it starts from and its reason, both or neither",
                executor.keyid
            ));
        }
    }
    let mut tools = BTreeSet::new();
    for tool in &read.revoked_tools {
        if !is_sha256(&tool.sha256) || !tools.insert(tool.sha256.as_str()) {
            problems.push(format!(
                "{:?}: a revoked tool is named by its sha256, once",
                tool.sha256
            ));
        }
        if tool.reason.trim().is_empty() {
            problems.push(format!("{}: a revocation gives its reason", tool.sha256));
        }
    }
    if problems.is_empty() {
        Ok(read)
    } else {
        Err(problems)
    }
}

/// The executors file at `path`, or why it is none (`formal/declaration`).
pub fn read_executors(path: &Path) -> Result<Executors, FormalError> {
    let shown = path.display().to_string();
    let text = std::fs::read_to_string(path).map_err(|e| FormalError::Declaration {
        manifest: shown.clone(),
        problems: vec![format!("cannot be read: {e}")],
    })?;
    parse_executors(&text).map_err(|problems| FormalError::Declaration {
        manifest: shown,
        problems,
    })
}

/// What a judge finds under an obligation's key.
#[derive(Debug, Clone, PartialEq)]
pub enum Found {
    /// A judgment an executor attests, read as evidence. Boxed: a judgment
    /// is many times the size of the reason a void record carries.
    Admitted(Box<Judgment>),
    /// A record revoked, and why: the obligation has none.
    Void(String),
}

/// The record `text`, read from `shown` for the obligation keyed `key`:
/// admitted, void, refused as `formal/discharge-unattested` where no
/// executor's signature attests it, or as `formal/declaration` where it is
/// no record of that key.
pub fn admit(shown: &str, text: &str, key: &str, trust: &Executors) -> Result<Found, FormalError> {
    let declaration = |problems: Vec<String>| FormalError::Declaration {
        manifest: shown.to_string(),
        problems,
    };
    let unattested = |problem: String| FormalError::DischargeUnattested {
        record: shown.to_string(),
        problems: vec![problem],
    };
    let envelope: Envelope = serde_json::from_str(text)
        .map_err(|e| declaration(vec![format!("is no DSSE envelope: {e}")]))?;
    if envelope.payload_type != PAYLOAD_TYPE {
        return Err(declaration(vec![format!(
            "carries {:?}, and a record carries an in-toto statement ({PAYLOAD_TYPE})",
            envelope.payload_type
        )]));
    }
    let [signature] = envelope.signatures.as_slice() else {
        return Err(unattested(format!(
            "is signed {} time(s), and a record is signed once, by the executor that wrote it",
            envelope.signatures.len()
        )));
    };
    let Some((executor, public_key)) = trust.key_of(&signature.keyid) else {
        return Err(unattested(format!(
            "is signed by {:?}, which is no executor of the integrator: a record it signs is advice, never evidence",
            signature.keyid
        )));
    };
    let body = Base64::decode_vec(&envelope.payload)
        .map_err(|e| declaration(vec![format!("its payload is no base64: {e}")]))?;
    let sig = Base64::decode_vec(&signature.sig)
        .map_err(|e| declaration(vec![format!("its signature is no base64: {e}")]))?;
    if !sce_rust_crypto::ed25519::verify(&public_key, &pae(PAYLOAD_TYPE, &body), &sig) {
        return Err(unattested(format!(
            "the signature of {} does not verify",
            signature.keyid
        )));
    }
    let statement: Value = serde_json::from_slice(&body)
        .map_err(|e| declaration(vec![format!("its statement is no JSON: {e}")]))?;
    if statement.get("_type").and_then(Value::as_str) != Some(STATEMENT_TYPE)
        || statement.get("predicateType").and_then(Value::as_str) != Some(PREDICATE_TYPE)
    {
        return Err(declaration(vec![format!(
            "is no in-toto statement of a judgment ({STATEMENT_TYPE}, {PREDICATE_TYPE})"
        )]));
    }
    let judgment: Judgment =
        serde_json::from_value(statement.get("predicate").cloned().unwrap_or(Value::Null))
            .map_err(|e| declaration(vec![format!("its predicate is no judgment: {e}")]))?;
    let mut problems = judgment.problems();
    let subject =
        serde_json::json!([{"name": judgment.obligation, "digest": {KEY_DIGEST: judgment.key}}]);
    if statement.get("subject") != Some(&subject) {
        problems
            .push("its subject is not the obligation it judges, by its name and key".to_string());
    }
    if judgment.key != key {
        problems.push(format!("is the record of {}, read for {key}", judgment.key));
    }
    if !problems.is_empty() {
        return Err(declaration(problems));
    }
    if judgment.executor != signature.keyid {
        return Err(unattested(format!(
            "names the executor {:?} and is signed by {:?}",
            judgment.executor, signature.keyid
        )));
    }
    if let Some(tool) = trust
        .revoked_tools
        .iter()
        .find(|tool| tool.sha256 == judgment.tool.sha256)
    {
        return Ok(Found::Void(format!(
            "made by {} {} ({}), which is revoked: {}",
            judgment.tool.name, judgment.tool.version, tool.sha256, tool.reason
        )));
    }
    if let Some(since) = executor
        .revoked_since
        .filter(|since| judgment.sequence >= *since)
    {
        return Ok(Found::Void(format!(
            "record {} of {}, whose records are revoked from {since}: {}",
            judgment.sequence,
            executor.keyid,
            executor.reason.as_deref().unwrap_or_default()
        )));
    }
    Ok(Found::Admitted(Box::new(judgment)))
}

/// Where the record of `key` is kept in the integrator's namespace of
/// `store`: in a directory named by the key's first two digits.
pub fn place(store: &Store, key: &str) -> PathBuf {
    store
        .root()
        .join(JUDGED)
        .join(&key[..2.min(key.len())])
        .join(format!("{key}.json"))
}

/// What `store` holds of the obligation keyed `key`: nothing, or what
/// [`admit`] makes of the record there.
pub fn find(store: &Store, key: &str, trust: &Executors) -> Result<Option<Found>, FormalError> {
    let at = place(store, key);
    match std::fs::read_to_string(&at) {
        Ok(text) => admit(&at.display().to_string(), &text, key, trust).map(Some),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(FormalError::Declaration {
            manifest: at.display().to_string(),
            problems: vec![format!("cannot be read: {e}")],
        }),
    }
}

/// What the store holds of one obligation, as a judgment reads it.
#[derive(Debug)]
pub enum Held {
    /// An attested judgment that it holds.
    Passes,
    /// An attested judgment that it is refuted, as it concludes.
    Refuted(String),
    /// No judgment that concludes: no record under its key, or one void, and
    /// why.
    Unjudged(String),
    /// A record that is no evidence, with its refusal.
    Refused(FormalError),
}

/// What `store` holds of the obligation keyed `key`, read as [`find`] reads
/// it: what the judge and the writer of the grandfather list both decide by.
pub fn held(store: &Store, key: &str, trust: &Executors) -> Held {
    match find(store, key, trust) {
        Ok(Some(Found::Admitted(judgment))) if judgment.verdict == Verdict::Holds => Held::Passes,
        Ok(Some(Found::Admitted(judgment))) => Held::Refuted(judgment.concluded()),
        Ok(Some(Found::Void(why))) => Held::Unjudged(format!("its record is void: {why}")),
        Ok(None) => Held::Unjudged("no record under its key".to_string()),
        Err(err) => Held::Refused(err),
    }
}

/// Keep `envelope` as the record of `key`, written whole beside its place
/// and moved into it: what an executor does with a judgment it signed.
pub fn put(store: &Store, key: &str, envelope: &Envelope) -> Result<PathBuf, String> {
    if !is_sha256(key) {
        return Err(format!("{key:?} is no key of the store"));
    }
    let at = place(store, key);
    let dir = at
        .parent()
        .ok_or_else(|| format!("{} has no directory", at.display()))?;
    std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
    let text = serde_json::to_string_pretty(envelope)
        .map_err(|e| format!("cannot write the record of {key}: {e}"))?;
    let beside = dir.join(format!(".{key}.{}.partial", std::process::id()));
    std::fs::write(&beside, format!("{text}\n"))
        .map_err(|e| format!("cannot write {}: {e}", beside.display()))?;
    std::fs::rename(&beside, &at).map_err(|e| {
        let _ = std::fs::remove_file(&beside);
        format!("cannot move {} to {}: {e}", beside.display(), at.display())
    })?;
    Ok(at)
}

/// Whether a judgment drawn from `seed` recomputes the record of `key`: one
/// in `rate`, the same for one seed and key on every machine.
pub fn sampled(seed: &[u8], key: &str, rate: u32) -> bool {
    if rate <= 1 {
        return true;
    }
    let digest = Sha256::new()
        .chain_update(b"sce-discharge-sample\0v1\0")
        .chain_update((seed.len() as u64).to_be_bytes())
        .chain_update(seed)
        .chain_update(key.as_bytes())
        .finalize();
    let mut first = [0u8; 8];
    first.copy_from_slice(&digest[..8]);
    u64::from_be_bytes(first) % u64::from(rate) == 0
}

/// The records of `read` a judgment drawn from `seed` recomputes: every one
/// made by a tool whose digest is not in `judged_tools`, and the others
/// one in `rate`.
pub fn to_recompute<'a>(
    read: &'a [Judgment],
    judged_tools: &BTreeSet<&str>,
    seed: &[u8],
    rate: u32,
) -> Vec<&'a Judgment> {
    read.iter()
        .filter(|judgment| {
            !judged_tools.contains(judgment.tool.sha256.as_str())
                || sampled(seed, &judgment.key, rate)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    type Mutation = (&'static str, fn(&mut Value));

    const KEY: &str = "4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c4c";

    fn pair() -> KeyPair {
        KeyPair::from_seed(&[7u8; 32])
    }

    fn judgment(discharger: &str, bounds: Option<BTreeMap<String, u64>>) -> Judgment {
        Judgment::of(Run {
            generator: &"0".repeat(64),
            obligation: "inductive:lamp.scxml:/scxml:Safe:On",
            key: KEY,
            discharger,
            tool: Tool {
                name: "apalache".to_string(),
                version: "0.47.2".to_string(),
                sha256: "a".repeat(64),
            },
            outcome: Outcome::Holds,
            detail: None,
            counts: BTreeMap::from([("states".to_string(), 4)]),
            bounds,
            output: b"The outcome is: NoError\n",
            executor: "integrator-1",
            sequence: 9,
        })
        .expect("a verdict is a record")
    }

    fn trust() -> Executors {
        Executors {
            v: VERSION,
            executors: vec![Executor {
                keyid: "integrator-1".to_string(),
                public_key: public_key_hex(&pair()),
                revoked_since: None,
                reason: None,
            }],
            revoked_tools: Vec::new(),
        }
    }

    fn schema(text: &str) -> jsonschema::JSONSchema {
        let schema: Value = serde_json::from_str(text).expect("the schema is JSON");
        jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(&schema)
            .expect("the schema compiles")
    }

    const JUDGMENT_SCHEMA: &str =
        include_str!("../../../../../schemas/sce-discharge-judgment.v1.schema.json");
    const EXECUTORS_SCHEMA: &str =
        include_str!("../../../../../schemas/sce-formal-executors.v1.schema.json");

    #[test]
    fn schema_files_declare_status() {
        for (text, status, file) in [
            (
                JUDGMENT_SCHEMA,
                JUDGMENT_SCHEMA_STATUS,
                "sce-discharge-judgment.v1.schema.json",
            ),
            (
                EXECUTORS_SCHEMA,
                EXECUTORS_SCHEMA_STATUS,
                "sce-formal-executors.v1.schema.json",
            ),
        ] {
            let schema: Value = serde_json::from_str(text).expect("the schema is JSON");
            assert_eq!(
                schema["x-sce-schema-status"].as_str(),
                Some(status),
                "schemas/{file} x-sce-schema-status disagrees with its constant; \
                 SCE_WIRE_CONTRACTS.md requires one commit to move both",
            );
        }
    }

    /// Turns red if a judgment an executor writes leaves its schema.
    #[test]
    fn a_judgment_validates_against_the_wire_schema() {
        let held = schema(JUDGMENT_SCHEMA);
        let mut bounds = BTreeMap::new();
        bounds.insert("depth".to_string(), 12);
        for written in [judgment("apalache", None), judgment("tlc", Some(bounds))] {
            assert!(written.problems().is_empty(), "{:?}", written.problems());
            let instance = serde_json::to_value(&written).expect("a judgment is JSON");
            let found: Vec<String> = match held.validate(&instance) {
                Ok(()) => Vec::new(),
                Err(errors) => errors.map(|e| e.to_string()).collect(),
            };
            assert!(found.is_empty(), "{found:?}");
        }
    }

    /// Turns red if the schema accepts a judgment the reader refuses: each
    /// case changes one field of a judgment first shown valid.
    #[test]
    fn the_judgment_schema_rejects_what_the_reader_refuses() {
        let held = schema(JUDGMENT_SCHEMA);
        let valid = serde_json::to_value(judgment("apalache", None)).expect("JSON");
        assert!(
            held.validate(&valid).is_ok(),
            "the control judgment must be valid, or a refusal below shows nothing"
        );
        let cases: [Mutation; 6] = [
            ("another version", |j| j["v"] = serde_json::json!(2)),
            ("a member the judgment does not have", |j| {
                j["note"] = serde_json::json!("x");
            }),
            ("a verdict that is no verdict", |j| {
                j["verdict"] = serde_json::json!("timeout");
            }),
            ("a key that is no sha256", |j| {
                j["key"] = serde_json::json!("ABC");
            }),
            ("a refutation that says nothing", |j| {
                j["verdict"] = serde_json::json!("refuted");
            }),
            ("no executor", |j| {
                j.as_object_mut().expect("an object").remove("executor");
            }),
        ];
        for (case, change) in cases {
            let mut changed = valid.clone();
            change(&mut changed);
            assert!(held.validate(&changed).is_err(), "{case} must be refused");
            let read = serde_json::from_value::<Judgment>(changed);
            assert!(
                !read.as_ref().is_ok_and(|j| j.problems().is_empty()),
                "the reader must refuse {case} too: {read:?}"
            );
        }
    }

    /// Turns red if the committed executors file, or one that names a key,
    /// leaves its schema or is not read.
    #[test]
    fn an_executors_file_validates_against_the_wire_schema() {
        let held = schema(EXECUTORS_SCHEMA);
        let named = serde_json::to_string(&trust()).expect("JSON");
        for text in [
            include_str!("../../../../../docs/formal/executors.json"),
            named.as_str(),
        ] {
            let instance: Value = serde_json::from_str(text).expect("JSON");
            let found: Vec<String> = match held.validate(&instance) {
                Ok(()) => Vec::new(),
                Err(errors) => errors.map(|e| e.to_string()).collect(),
            };
            assert!(found.is_empty(), "{found:?}");
            assert!(parse_executors(text).is_ok(), "{text}");
        }
    }

    /// Turns red if the schema accepts an executors file the reader refuses.
    #[test]
    fn the_executors_schema_rejects_what_the_reader_refuses() {
        let held = schema(EXECUTORS_SCHEMA);
        let valid = serde_json::to_value(trust()).expect("JSON");
        assert!(
            held.validate(&valid).is_ok(),
            "the control file must be valid, or a refusal below shows nothing"
        );
        let cases: [Mutation; 5] = [
            ("another version", |t| t["v"] = serde_json::json!(2)),
            ("a public key that is no key", |t| {
                t["executors"][0]["public_key"] = serde_json::json!("00");
            }),
            ("a revocation with no reason", |t| {
                t["executors"][0]["revoked_since"] = serde_json::json!(3);
            }),
            ("a revoked tool with no reason", |t| {
                t["revoked_tools"] = serde_json::json!([{"sha256": "b".repeat(64), "reason": ""}]);
            }),
            ("a member the file does not have", |t| {
                t["note"] = serde_json::json!("x");
            }),
        ];
        for (case, change) in cases {
            let mut changed = valid.clone();
            change(&mut changed);
            assert!(held.validate(&changed).is_err(), "{case} must be refused");
            assert!(
                parse_executors(&changed.to_string()).is_err(),
                "the reader must refuse {case} too"
            );
        }
    }

    /// Turns red if a record an executor signs is not admitted as it was
    /// written, or one whose statement was changed after it was signed is.
    #[test]
    fn a_signed_judgment_is_admitted_and_a_changed_one_is_not() {
        let written = judgment("apalache", None);
        let envelope = attest(&written, &pair());
        let text = serde_json::to_string(&envelope).expect("JSON");
        assert_eq!(
            admit("r.json", &text, KEY, &trust()).expect("admitted"),
            Found::Admitted(Box::new(written.clone()))
        );
        let mut changed = written.clone();
        changed.counts.insert("states".to_string(), 5);
        let forged = Envelope {
            payload: Base64::encode_string(
                &serde_json::to_vec(&statement(&changed)).expect("JSON"),
            ),
            ..envelope
        };
        match admit(
            "r.json",
            &serde_json::to_string(&forged).expect("JSON"),
            KEY,
            &trust(),
        ) {
            Err(FormalError::DischargeUnattested { problems, .. }) => {
                assert!(problems[0].contains("does not verify"), "{problems:?}")
            }
            other => panic!("a changed statement is refused: {other:?}"),
        }
    }

    /// Turns red if the sample stops being one in the rate, or moves between
    /// two machines for one seed and key, or a tool not judged before is not
    /// recomputed every time.
    #[test]
    fn a_judgment_recomputes_one_record_in_the_rate_and_every_new_tool() {
        let keys: Vec<String> = (0..3200u32)
            .map(|n| crate::formal::discharge::sha256_hex(&n.to_be_bytes()))
            .collect();
        let drawn = keys
            .iter()
            .filter(|key| sampled(b"judgment-1", key, SAMPLE_RATE))
            .count();
        assert!(
            (50..=150).contains(&drawn),
            "{drawn} of 3200 drawn at 1 in 32"
        );
        assert_eq!(
            sampled(b"judgment-1", &keys[0], SAMPLE_RATE),
            sampled(b"judgment-1", &keys[0], SAMPLE_RATE)
        );
        assert!(keys.iter().all(|key| sampled(b"s", key, 1)));
        let read = vec![judgment("apalache", None)];
        let none = BTreeSet::new();
        assert_eq!(to_recompute(&read, &none, b"s", u32::MAX).len(), 1);
        let judged: BTreeSet<&str> = [read[0].tool.sha256.as_str()].into_iter().collect();
        let again = to_recompute(&read, &judged, b"s", u32::MAX);
        assert_eq!(again.len(), usize::from(sampled(b"s", KEY, u32::MAX)));
    }
}
