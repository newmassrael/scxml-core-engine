// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The discharge cache of ADR 0169, D6: what a discharger concluded of one
//! set of obligations, kept under the digest of everything the conclusion is
//! a function of, so that a judge asked the same question again reads the
//! answer instead of computing it.
//!
//! The store is addressed by content. A key is the sha256 of the inputs a
//! discharger declares, each a named field, length-prefixed and tagged with
//! the store's domain and the discharger's name, so no two inputs that differ
//! hash alike by running together and no two dischargers share a key. Nothing
//! is keyed by a name or a time: a changed input is another key, and nothing
//! expires (a build system's constructive trace; Mokhov, Mitchell and Peyton
//! Jones, Build Systems a la Carte, 2018). Every input is declared by the
//! discharger that keys it; none is discovered by watching a run.
//!
//! Of a prover only a discharge is kept. A result that is no verdict (a tool
//! out of memory, a run cut short, a tool that could not run) and a
//! refutation are never stored, so a record of a prover read is always the
//! statement that every obligation it covers was discharged, by the tool and
//! the release it names, with the counts and the per-obligation result that
//! tool reported. Of TLC, a run of the properties judge, the store keeps the
//! answer whose every part is a function of the run's key, the property it
//! holds or the behaviour it found that breaks one, and no result that is no
//! verdict ([`super::run_store`]; docs/adr/0230): which run a judgement
//! passes by is the judgement's to say, not the run's.
//!
//! A record that cannot be read, is of another version or another key, or
//! names another discharger is no record: the judge runs the discharger again
//! and writes it anew. A record is written whole and moved into place, so a
//! judge interrupted while writing leaves the record before it or none.
//!
//! Its first discharger is TLAPS ([`super::tlaps`]): a module of a theorem's
//! proof, keyed by its text, the texts of every module it reads, the pinned
//! release of tlapm, the options that change what it proves and the reader of
//! its output. Its second is Kani (`super::seams`): an implementation of a
//! seam whose every harness held, keyed by the seam and the documents it
//! imports, the generated harness, every tracked file of the packages its
//! crate is built from, the lock file, the pinned release and the versions of
//! the rule and of the reader of Kani's output (docs/adr/0170, the amendment of
//! order step 3, item 10). Its third is Verus (`super::seam_verus`): the
//! specification of an implementation of a pure seam that verified, keyed by
//! the seam and the documents it imports, the specification with the body's
//! blocks written in, the pinned release and the version of the reader of
//! Verus's output (docs/adr/0170, the amendment in order step 7). Beside the
//! provers it keeps TLC's (`super::run_store`): one run of the properties judge, keyed by
//! every file it is staged with, the module it checks, the graph it is asked
//! to write and how it is read, whether it is given Apalache's modules, and
//! the judge's digest, which holds the pinned TLC, Java and Apalache and the
//! sources of this generator (docs/adr/0230).
//!
//! This module is a machine's own namespace (`local`), written and read by
//! the judges run on it: a record of it is a machine's memory of its own runs,
//! and never evidence for another machine. ADR 0169 D6's namespace of the
//! integrator, whose records are signed by the executor that wrote them, and
//! the sample of records a judge recomputes, are `super::attestation`'s;
//! certificates a small checker reads are not built.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use super::FormalError;

/// The surface's stability (`SCE_WIRE_CONTRACTS.md`), which the header of
/// `schemas/sce-discharge-record.v1.schema.json` repeats.
pub const DISCHARGE_SCHEMA_STATUS: &str = "pre-release";

/// What a record names itself.
pub const RECORD: &str = "sce-discharge-record";

/// The version of the record's format this judge writes and reads.
pub const VERSION: u32 = 1;

/// The namespace a machine writes its own records in.
pub const LOCAL: &str = "local";

/// The variable that names the store's root, where it is not the default.
pub const ROOT_VARIABLE: &str = "SCE_DISCHARGE_CACHE";

/// The tag every key's digest starts with: the store and the version of its
/// keys, so a digest of the same bytes for another purpose is another value.
const DOMAIN: &[u8] = b"sce-discharge-key\0v1\0";

/// A program that discharges obligations, and whose conclusions the store
/// keeps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Discharger {
    /// TLAPS, on one module of a theorem's proof.
    Tlaps,
    /// Kani, on the harnesses of one Rust implementation of a seam.
    Kani,
    /// Verus, on the specification of one implementation of a pure seam.
    Verus,
    /// CBMC, on the harness of one C11 implementation of a seam
    /// (docs/adr/0170, the amendment of order step 4).
    Cbmc,
    /// TLC, on one run of the properties judge (docs/adr/0230).
    Tlc,
}

impl Discharger {
    /// The discharger's name, as a record spells it.
    pub fn name(self) -> &'static str {
        match self {
            Discharger::Tlaps => "tlaps",
            Discharger::Kani => "kani",
            Discharger::Verus => "verus",
            Discharger::Cbmc => "cbmc",
            Discharger::Tlc => "tlc",
        }
    }

    /// What a record of this discharger says, the one verdict the store
    /// keeps of it: a prover's discharge, or TLC's answer.
    pub fn kept(self) -> Verdict {
        match self {
            Discharger::Tlaps | Discharger::Kani | Discharger::Verus | Discharger::Cbmc => {
                Verdict::Discharged
            }
            Discharger::Tlc => Verdict::Answered,
        }
    }
}

/// A key of the store: the lowercase hex sha256 of a discharge's inputs.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Key(String);

impl Key {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The inputs of one discharge, fed in one at a time, each by its name.
pub struct KeyInputs {
    hasher: Sha256,
}

impl KeyInputs {
    /// The inputs of a discharge by `discharger`.
    pub fn of(discharger: Discharger) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(DOMAIN);
        feed(&mut hasher, "discharger", discharger.name().as_bytes());
        Self { hasher }
    }

    /// The inputs of the key an obligation of `kind` carries in a manifest
    /// of obligations (docs/adr/0169, D5): the content its discharge is a
    /// function of, whichever discharger takes it. It is tagged as an
    /// obligation's, not a discharger's, so it is never the key of a record
    /// the store keeps.
    pub fn obligation(kind: &str) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(DOMAIN);
        feed(&mut hasher, "obligation", kind.as_bytes());
        Self { hasher }
    }

    /// The inputs of the digest a models manifest records of what it imports
    /// (docs/adr/0220, D3): each module it takes, with its declaration by its
    /// own manifest, and the text of every module that comes with it. It is
    /// tagged as an import's, so it is never the key of a record the store
    /// keeps, nor an obligation's.
    pub fn import() -> Self {
        let mut hasher = Sha256::new();
        hasher.update(DOMAIN);
        feed(&mut hasher, "import", b"models");
        Self { hasher }
    }

    /// The inputs of the key of one unit of the judgement of a models
    /// manifest under the definition `scheme` names (docs/adr/0226): what
    /// the judge reads when it judges the unit. It is tagged as a unit's, so
    /// it is never the key of a record the store keeps, an obligation's nor
    /// an import's.
    pub fn unit(scheme: &str) -> Self {
        let mut hasher = Sha256::new();
        hasher.update(DOMAIN);
        feed(&mut hasher, "unit", scheme.as_bytes());
        Self { hasher }
    }

    /// One more input, `value` under the name `name`.
    pub fn field(mut self, name: &str, value: &[u8]) -> Self {
        feed(&mut self.hasher, name, value);
        self
    }

    /// The key of every input fed.
    pub fn key(self) -> Key {
        Key(format!("{:x}", self.hasher.finalize()))
    }
}

/// Feed `name` and `value`, each after its length.
fn feed(hasher: &mut Sha256, name: &str, value: &[u8]) {
    hasher.update((name.len() as u64).to_be_bytes());
    hasher.update(name.as_bytes());
    hasher.update((value.len() as u64).to_be_bytes());
    hasher.update(value);
}

/// The lowercase hex sha256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

/// The tool a discharge was made by, as its pin names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tool {
    pub name: String,
    pub version: String,
    /// The sha256 its pin admits it by.
    pub sha256: String,
}

/// What a record says of what it covers ([`Discharger::kept`]). No
/// refutation of a prover is kept, and no result that is no verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    /// Every obligation it covers was discharged.
    Discharged,
    /// TLC answered the run it covers with a verdict, which the record's
    /// result holds: the property held, or the behaviour that breaks it.
    Answered,
}

/// One discharge, as the store keeps it
/// (`schemas/sce-discharge-record.v1.schema.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    pub record: String,
    pub v: u32,
    /// The digest of the sources of the judge that wrote it, which names the
    /// writer and is no part of the key.
    pub generator: String,
    pub key: String,
    pub discharger: Discharger,
    /// What was discharged, for a person reading the store: a module's name.
    pub subject: String,
    pub tool: Tool,
    pub verdict: Verdict,
    /// The counts the tool reported, by what they count.
    pub counts: BTreeMap<String, u64>,
    /// The sha256 of what the tool printed.
    pub output_sha256: String,
    /// The host it ran on, where its name could be read.
    pub ran_on: Option<String>,
    /// What the discharger reads back as its result, in its own shape.
    pub result: Value,
}

/// What a discharger concluded of what one key is the digest of, before a
/// judge writes it down as a [`Record`] ([`Conclusion::written_by`]).
#[derive(Debug, Clone)]
pub struct Conclusion<'a> {
    pub key: &'a Key,
    pub discharger: Discharger,
    /// What was discharged, for a person reading the store: a module's name.
    pub subject: &'a str,
    pub tool: Tool,
    /// The counts the tool reported, by what they count.
    pub counts: BTreeMap<String, u64>,
    /// What the tool printed.
    pub output: &'a [u8],
    /// What the discharger reads back as its result, in its own shape.
    pub result: Value,
}

impl Conclusion<'_> {
    /// The record of it, written by the judge of the generator whose sources
    /// have the digest `generator`: the one verdict the store keeps of its
    /// discharger ([`Discharger::kept`]).
    pub fn written_by(self, generator: &str) -> Record {
        let Self {
            key,
            discharger,
            subject,
            tool,
            counts,
            output,
            result,
        } = self;
        Record {
            record: RECORD.to_string(),
            v: VERSION,
            generator: generator.to_string(),
            key: key.as_str().to_string(),
            discharger,
            subject: subject.to_string(),
            tool,
            verdict: discharger.kept(),
            counts,
            output_sha256: sha256_hex(output),
            ran_on: host_name(),
            result,
        }
    }
}

/// The name of the host, as its kernel gives it.
pub(super) fn host_name() -> Option<String> {
    std::fs::read_to_string("/proc/sys/kernel/hostname")
        .ok()
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty())
}

/// A store of records under one root.
#[derive(Debug, Clone)]
pub struct Store {
    root: PathBuf,
}

impl Store {
    /// The store under `root`.
    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// This machine's store: the directory `SCE_DISCHARGE_CACHE` names, or
    /// `~/.cache/sce-formal/discharge` beside the pinned tools.
    pub fn local() -> Result<Self, FormalError> {
        let named = std::env::var_os(ROOT_VARIABLE).filter(|named| !named.is_empty());
        if let Some(named) = named {
            return Ok(Self::at(named));
        }
        let home = std::env::var_os("HOME")
            .filter(|home| !home.is_empty())
            .ok_or_else(|| FormalError::ToolUnavailable {
                tool: "the discharge cache".to_string(),
                detail: format!("HOME is not set and {ROOT_VARIABLE} names no directory"),
            })?;
        Ok(Self::at(
            PathBuf::from(home)
                .join(".cache")
                .join("sce-formal")
                .join("discharge"),
        ))
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Where the record of `key` is kept: under the namespace, in a
    /// directory named by the key's first two digits.
    pub fn place(&self, key: &Key) -> PathBuf {
        let digits = key.as_str();
        self.root
            .join(LOCAL)
            .join(&digits[..2.min(digits.len())])
            .join(format!("{digits}.json"))
    }

    /// The record of `key` by `discharger`, where the store holds one that
    /// can be read as it: anything else is no record.
    pub fn get(&self, key: &Key, discharger: Discharger) -> Option<Record> {
        let text = std::fs::read_to_string(self.place(key)).ok()?;
        let record: Record = serde_json::from_str(&text).ok()?;
        let fits = record.record == RECORD
            && record.v == VERSION
            && record.key == key.as_str()
            && record.discharger == discharger
            && record.verdict == discharger.kept();
        fits.then_some(record)
    }

    /// Keep `record` under its key, written whole beside its place and
    /// moved into it. A store that cannot be written is said, and judges
    /// nothing: the caller goes on without it.
    pub fn put(&self, record: &Record) -> Result<PathBuf, String> {
        let well_formed = record.key.len() == 64
            && record
                .key
                .chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase());
        if !well_formed {
            return Err(format!("{:?} is no key of the store", record.key));
        }
        let place = self.place(&Key(record.key.clone()));
        let dir = place
            .parent()
            .ok_or_else(|| format!("{} has no directory", place.display()))?;
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        let text = serde_json::to_string_pretty(record)
            .map_err(|e| format!("cannot write the record of {}: {e}", record.key))?;
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        let beside = dir.join(format!(
            ".{}.{}.{nanos}.partial",
            record.key,
            std::process::id()
        ));
        std::fs::write(&beside, format!("{text}\n"))
            .map_err(|e| format!("cannot write {}: {e}", beside.display()))?;
        std::fs::rename(&beside, &place).map_err(|e| {
            let _ = std::fs::remove_file(&beside);
            format!(
                "cannot move {} to {}: {e}",
                beside.display(),
                place.display()
            )
        })?;
        Ok(place)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formal::WorkDir;

    /// One change of a valid record the schema must refuse, by what it breaks.
    type Mutation = (&'static str, fn(&mut Value));

    fn schema() -> Value {
        serde_json::from_str(include_str!(
            "../../../../../schemas/sce-discharge-record.v1.schema.json"
        ))
        .expect("the discharge record schema is JSON")
    }

    fn key() -> Key {
        KeyInputs::of(Discharger::Tlaps)
            .field("module", b"---- MODULE M ----\n====\n")
            .key()
    }

    /// The generator the records of these tests are written by.
    const WRITER: &str = "00112233445566778899aabbccddeeff00112233445566778899aabbccddeeff";

    fn record() -> Record {
        Conclusion {
            key: &key(),
            discharger: Discharger::Tlaps,
            subject: "M",
            tool: Tool {
                name: "tlaps".to_string(),
                version: "1.5.0".to_string(),
                sha256: "e".repeat(64),
            },
            counts: BTreeMap::from([("obligations".to_string(), 3)]),
            output: b"@!!BEGIN\n",
            result: serde_json::json!({"obligations": [{
                "id": 1,
                "line": 4,
                "status": "proved",
                "rlimit": 30_000_000,
                "rlimit_count": 27_816_998
            }]}),
        }
        .written_by(WRITER)
    }

    /// Turns red if a record names another writer than the one it was handed.
    #[test]
    fn a_record_names_the_generator_that_wrote_it() {
        assert_eq!(record().generator, WRITER);
    }

    #[test]
    fn schema_file_declares_status() {
        assert_eq!(
            schema()["x-sce-schema-status"].as_str(),
            Some(DISCHARGE_SCHEMA_STATUS),
            "schemas/sce-discharge-record.v1.schema.json x-sce-schema-status disagrees with \
             DISCHARGE_SCHEMA_STATUS; SCE_WIRE_CONTRACTS.md requires one commit to move both",
        );
    }

    /// Turns red if the record leaves its schema: a field renamed, a verdict
    /// spelled otherwise, or the version moved on one side alone.
    #[test]
    fn a_record_validates_against_the_wire_schema() {
        let schema = schema();
        let validator = jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(&schema)
            .expect("the discharge record schema compiles");
        let instance = serde_json::to_value(record()).expect("the record is JSON");
        let found: Vec<String> = match validator.validate(&instance) {
            Ok(()) => Vec::new(),
            Err(errors) => errors.map(|e| e.to_string()).collect(),
        };
        assert!(found.is_empty(), "{found:?}");
        assert_eq!(
            schema["properties"]["v"]["const"].as_u64(),
            Some(u64::from(VERSION))
        );
    }

    /// Turns red if the schema accepts a record the store never writes: each
    /// case changes one field of a record first shown valid.
    #[test]
    fn the_record_schema_rejects_what_the_store_does_not_write() {
        let schema = schema();
        let validator = jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(&schema)
            .expect("the discharge record schema compiles");
        let valid = serde_json::to_value(record()).expect("the record is JSON");
        assert!(
            validator.validate(&valid).is_ok(),
            "the control record must be valid, or a refusal below shows nothing"
        );
        let cases: [Mutation; 9] = [
            ("a record without the generator stamp", |record| {
                record
                    .as_object_mut()
                    .expect("a record is an object")
                    .remove("generator");
            }),
            ("a stamp that is a crate version", |record| {
                record["generator"] = serde_json::json!("0.1.0");
            }),
            ("a key that is no sha256", |record| {
                record["key"] = serde_json::json!("abc");
            }),
            ("a refutation, which the store never keeps", |record| {
                record["verdict"] = serde_json::json!("refuted");
            }),
            ("a discharger the store does not know", |record| {
                record["discharger"] = serde_json::json!("z3");
            }),
            ("a member the record does not have", |record| {
                record["note"] = serde_json::json!("x");
            }),
            (
                "an obligation of TLAPS with a member it does not have",
                |record| {
                    record["result"]["obligations"][0]["note"] = serde_json::json!("x");
                },
            ),
            ("an obligation of TLAPS whose work is no count", |record| {
                record["result"]["obligations"][0]["rlimit_count"] = serde_json::json!(-1);
            }),
            ("a bound of z3's work past what z3 counts to", |record| {
                record["result"]["obligations"][0]["rlimit"] = serde_json::json!(4_294_967_296_u64);
            }),
        ];
        for (case, change) in cases {
            let mut changed = valid.clone();
            change(&mut changed);
            assert!(
                validator.validate(&changed).is_err(),
                "{case} must be refused"
            );
        }
    }

    /// Turns red if two inputs that differ, by a byte or by where one ends
    /// and the next starts, share a key, or one input gives two keys.
    #[test]
    fn a_key_is_the_digest_of_every_input_each_apart() {
        let of = |fields: &[(&str, &str)]| {
            fields
                .iter()
                .fold(KeyInputs::of(Discharger::Tlaps), |inputs, (name, value)| {
                    inputs.field(name, value.as_bytes())
                })
                .key()
        };
        let one = of(&[("a", "xy"), ("b", "z")]);
        assert_eq!(one, of(&[("a", "xy"), ("b", "z")]));
        assert_ne!(
            one,
            of(&[("a", "x"), ("b", "yz")]),
            "where an input ends is input"
        );
        assert_ne!(
            one,
            of(&[("a", "xy"), ("c", "z")]),
            "an input's name is input"
        );
        assert_ne!(one, of(&[("a", "xy"), ("b", "Z")]));
        assert_eq!(one.as_str().len(), 64);
    }

    /// Turns red if an obligation's key is a discharger's of the same inputs,
    /// or two kinds of obligation given the same inputs share a key.
    #[test]
    fn an_obligation_keys_apart_from_every_discharge() {
        let inductive = KeyInputs::obligation("inductive").field("x", b"1").key();
        assert_ne!(
            inductive,
            KeyInputs::obligation("total").field("x", b"1").key()
        );
        for discharger in [
            Discharger::Tlaps,
            Discharger::Kani,
            Discharger::Verus,
            Discharger::Cbmc,
            Discharger::Tlc,
        ] {
            assert_ne!(inductive, KeyInputs::of(discharger).field("x", b"1").key());
            assert_ne!(
                KeyInputs::obligation(discharger.name())
                    .field("x", b"1")
                    .key(),
                KeyInputs::of(discharger).field("x", b"1").key(),
                "an obligation's tag is input"
            );
        }
    }

    /// Turns red if two dischargers given the same inputs share a key, if a
    /// record of Kani, of Verus or of CBMC leaves the schema, or if it is read
    /// back as another discharger's.
    #[test]
    fn each_discharger_keys_apart_and_keeps_its_own_records() {
        let tlaps = KeyInputs::of(Discharger::Tlaps).field("x", b"1").key();
        let kani = KeyInputs::of(Discharger::Kani).field("x", b"1").key();
        let verus = KeyInputs::of(Discharger::Verus).field("x", b"1").key();
        let cbmc = KeyInputs::of(Discharger::Cbmc).field("x", b"1").key();
        let tlc = KeyInputs::of(Discharger::Tlc).field("x", b"1").key();
        let keys = [&tlaps, &kani, &verus, &cbmc, &tlc];
        for (i, a) in keys.iter().enumerate() {
            for b in &keys[i + 1..] {
                assert_ne!(a, b, "the discharger's name is input");
            }
        }
        let mut kept = record();
        kept.discharger = Discharger::Kani;
        kept.key = kani.as_str().to_string();
        kept.subject = "CopyingLinkTx of stdlib/link/link_tx.scxml".to_string();
        let instance = serde_json::to_value(&kept).expect("the record is JSON");
        assert_eq!(instance["discharger"], serde_json::json!("kani"));
        let schema = schema();
        let validator = jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(&schema)
            .expect("the discharge record schema compiles");
        assert!(
            validator.validate(&instance).is_ok(),
            "the schema must know the discharger Kani"
        );
        let dir = WorkDir::new("test-discharge-kani").expect("a working directory");
        let store = Store::at(dir.path());
        store.put(&kept).expect("kept");
        assert_eq!(store.get(&kani, Discharger::Kani), Some(kept));
        assert_eq!(store.get(&kani, Discharger::Tlaps), None);
        assert_eq!(store.get(&kani, Discharger::Verus), None);

        let mut specified = record();
        specified.discharger = Discharger::Verus;
        specified.key = verus.as_str().to_string();
        specified.subject =
            "Ruler of backends/rust/seam-conformance/documents/measure.scxml".to_string();
        let instance = serde_json::to_value(&specified).expect("the record is JSON");
        assert_eq!(instance["discharger"], serde_json::json!("verus"));
        assert!(
            validator.validate(&instance).is_ok(),
            "the schema must know the discharger Verus"
        );
        store.put(&specified).expect("kept");
        assert_eq!(store.get(&verus, Discharger::Verus), Some(specified));
        assert_eq!(store.get(&verus, Discharger::Kani), None);

        let mut proved = record();
        proved.discharger = Discharger::Cbmc;
        proved.key = cbmc.as_str().to_string();
        proved.subject =
            "backends/c/runtime/seams/monotonic_clock.c of stdlib/clock/monotonic_clock.scxml"
                .to_string();
        let instance = serde_json::to_value(&proved).expect("the record is JSON");
        assert_eq!(instance["discharger"], serde_json::json!("cbmc"));
        assert!(
            validator.validate(&instance).is_ok(),
            "the schema must know the discharger CBMC"
        );
        store.put(&proved).expect("kept");
        assert_eq!(store.get(&cbmc, Discharger::Cbmc), Some(proved));
        assert_eq!(store.get(&cbmc, Discharger::Kani), None);
    }

    /// docs/adr/0230: a run of TLC is kept as its answer, `answered`, with
    /// what TLC said and what the judge read, valid against the schema, and
    /// read back as TLC's alone; the schema refuses an answer kept as a
    /// prover's discharge, a prover's discharge kept as an answer, a status
    /// that is no verdict, and a result of another shape. Turns red if a
    /// record of TLC is kept or read as another discharger's, or the schema
    /// takes what the store of runs never writes.
    #[test]
    fn a_run_of_tlc_is_kept_as_its_answer() {
        let key = KeyInputs::of(Discharger::Tlc).field("x", b"1").key();
        let answered = Conclusion {
            key: &key,
            discharger: Discharger::Tlc,
            subject: "Turnstile under Turnstile.cfg",
            tool: Tool {
                name: "tla2tools".to_string(),
                version: "1.8.0".to_string(),
                sha256: "e".repeat(64),
            },
            counts: BTreeMap::from([("distinct_states".to_string(), 12)]),
            output: b"Model checking completed. No error has been found.\n",
            result: serde_json::json!({
                "status": 0,
                "output": "Model checking completed. No error has been found.\n",
                "read": null
            }),
        }
        .written_by(WRITER);
        assert_eq!(answered.verdict, Verdict::Answered);
        let schema = schema();
        let validator = jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(&schema)
            .expect("the discharge record schema compiles");
        let valid = serde_json::to_value(&answered).expect("the record is JSON");
        assert_eq!(valid["discharger"], serde_json::json!("tlc"));
        assert_eq!(valid["verdict"], serde_json::json!("answered"));
        assert!(
            validator.validate(&valid).is_ok(),
            "the control record must be valid, or a refusal below shows nothing"
        );
        let cases: [Mutation; 5] = [
            ("an answer kept as a discharge", |record| {
                record["verdict"] = serde_json::json!("discharged");
            }),
            ("a status that is no verdict", |record| {
                record["result"]["status"] = serde_json::json!(150);
            }),
            ("a result without what TLC printed", |record| {
                record["result"]
                    .as_object_mut()
                    .expect("an object")
                    .remove("output");
            }),
            ("a result with a member it does not have", |record| {
                record["result"]["note"] = serde_json::json!("x");
            }),
            ("a prover's discharge kept as an answer", |record| {
                record["discharger"] = serde_json::json!("tlaps");
            }),
        ];
        for (case, change) in cases {
            let mut changed = valid.clone();
            change(&mut changed);
            assert!(
                validator.validate(&changed).is_err(),
                "{case} must be refused"
            );
        }
        let dir = WorkDir::new("test-discharge-tlc").expect("a working directory");
        let store = Store::at(dir.path());
        store.put(&answered).expect("kept");
        assert_eq!(store.get(&key, Discharger::Tlc), Some(answered));
        assert_eq!(store.get(&key, Discharger::Tlaps), None);
    }

    /// Turns red if a record kept is not read back as it was, or a record of
    /// another key, another discharger or another version, or one that
    /// cannot be read, is read as a discharge.
    #[test]
    fn a_record_is_read_back_only_as_it_was_kept() {
        let dir = WorkDir::new("test-discharge").expect("a working directory");
        let store = Store::at(dir.path());
        let kept = record();
        let place = store.put(&kept).expect("kept");
        assert!(place.starts_with(dir.path().join(LOCAL)));
        assert_eq!(store.get(&key(), Discharger::Tlaps), Some(kept.clone()));
        let other = KeyInputs::of(Discharger::Tlaps)
            .field("module", b"other")
            .key();
        assert_eq!(store.get(&other, Discharger::Tlaps), None);
        let mut moved = serde_json::to_value(&kept).expect("JSON");
        moved["v"] = serde_json::json!(2);
        std::fs::write(&place, moved.to_string()).expect("written");
        assert_eq!(
            store.get(&key(), Discharger::Tlaps),
            None,
            "another version"
        );
        std::fs::write(&place, "{").expect("written");
        assert_eq!(store.get(&key(), Discharger::Tlaps), None, "no record");
        let mut misplaced = kept.clone();
        misplaced.key = other.as_str().to_string();
        let elsewhere = store.put(&misplaced).expect("kept");
        std::fs::copy(&elsewhere, &place).expect("copied");
        assert_eq!(
            store.get(&key(), Discharger::Tlaps),
            None,
            "a record under another key's place"
        );
        let leftovers: Vec<_> = std::fs::read_dir(place.parent().expect("a directory"))
            .expect("the directory")
            .filter_map(Result::ok)
            .filter(|entry| entry.file_name().to_string_lossy().ends_with(".partial"))
            .collect();
        assert!(leftovers.is_empty(), "nothing is left half written");
        let mut unkeyed = kept;
        unkeyed.key = "../x".to_string();
        assert!(store.put(&unkeyed).is_err());
    }
}
