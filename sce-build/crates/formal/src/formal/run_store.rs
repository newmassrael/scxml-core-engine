// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The store of the runs of TLC a judgement of properties makes
//! (docs/adr/0230): each run keyed as docs/adr/0169, D6 keys a discharge, by
//! everything its answer is a function of, looked up before the run is made
//! and written after, in this machine's namespace of the discharge store
//! ([`super::discharge`], under [`Discharger::Tlc`]). A judgement asked
//! again reads the answer of every run whose key did not move, and makes only
//! the others; what it then says of each guarantee is read of those answers
//! as it is read of answers just given.
//!
//! A run's key ([`RunStore::key`]) is the sha256, after the store's domain
//! and the discharger's name, of: the word of its definition
//! ([`RUN_KEY_SCHEME`]); the judge's digest (`super::verdicts::tool_digest`:
//! the pinned TLC by everything its jar is built from, the Java runtime, the
//! Apalache whose modules TLC is given, the sources of this generator, which
//! hold the classes TLC is given and every option the judge gives it, and the
//! modules of the semantics); whether TLC is given Apalache's standard
//! modules, and with them the judge's folds; the module the run checks and
//! the name of its configuration; the graph TLC is asked to write and how the
//! judge reads it; and every file the run is staged with, by the name it is
//! staged under, each the sha256 of its bytes (`tlc::Run::staged_files`, the
//! one account the run is staged by), the configuration among them. The
//! processors and the memory a run is given are no part of it: neither moves
//! what TLC answers, and a run that ran out of memory answered nothing.
//!
//! What is kept ([`kept`]) is an answer every part of which is a function of
//! the key: a run that holds, whose search was whole and whose counts the
//! fingerprints and the seed fix; and a behaviour that breaks a property,
//! found by a run made with one worker, which searches in the one order the
//! fingerprints and the seed fix. A run with more workers finds a behaviour
//! in the order its threads happen to take, which may be another behaviour,
//! or another property among those it checks, so its violation is not kept.
//! No result that is no verdict is kept: a status that is neither, a run
//! that ran out of memory or could not run, a graph not read whole.
//!
//! The store is read only where the judgement is asked to
//! (`formal properties --stored`), and no gate and no landing judge asks,
//! so none reads this machine's memory of its own runs as evidence
//! (docs/adr/0169, D6). What a judgement read and what it made is said of
//! each run ([`RunStore::said`]).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use serde::de::DeserializeOwned;
use serde::Serialize;

use super::discharge::{self, sha256_hex, Conclusion, Discharger, Key, KeyInputs, Store};
use super::{progress, tlc, toolchain, FormalError};

/// The word that names the definition of a run's key: a new definition is a
/// new word, so a record kept under the old one is never read as one of the
/// new.
pub const RUN_KEY_SCHEME: &str = "sce-formal-run-key.1";

/// How the answer of a run that reads TLC's answer alone is read.
const ANSWER: &str = "answer";

/// The store a judgement reads and writes its runs in, and what it said of
/// each run it made or read.
#[derive(Debug)]
pub struct RunStore {
    store: Store,
    /// The digest of the sources of the generator the judge is part of, which
    /// a record names as its writer.
    generator: String,
    /// The digest of the judge (`super::verdicts::tool_digest`).
    judge: String,
    /// The pinned TLC, as a record names it.
    tool: discharge::Tool,
    /// Each run made or read, by its number, with its line.
    said: Mutex<Vec<(usize, String)>>,
}

/// An answer the store holds.
struct Held<T> {
    status: i32,
    output: String,
    read: T,
}

impl RunStore {
    /// This machine's store (`discharge::Store::local`), of the judge of the
    /// generator whose sources have the digest `generator`; none of a
    /// generator that carries no digest of its sources ([`witnessed`]).
    pub fn local(generator: &str) -> Result<Self, FormalError> {
        witnessed(generator)?;
        Ok(Self::at(generator, Store::local()?))
    }

    /// The store under `store`, of the judge of the generator whose sources
    /// have the digest `generator`.
    pub fn at(generator: &str, store: Store) -> Self {
        let pins = toolchain::pinned();
        Self::of_judge(
            generator,
            store,
            super::verdicts::tool_digest(generator),
            discharge::Tool {
                name: "tla2tools".to_string(),
                version: pins.tlc.version.clone(),
                sha256: pins.tlc.sha256.clone(),
            },
        )
    }

    /// The store under `store`, of the judge of `generator` whose digest is
    /// `judge` and whose TLC is `tool`.
    fn of_judge(generator: &str, store: Store, judge: String, tool: discharge::Tool) -> Self {
        Self {
            store,
            generator: generator.to_string(),
            judge,
            tool,
            said: Mutex::new(Vec::new()),
        }
    }

    /// Where the store is.
    pub fn root(&self) -> &Path {
        self.store.root()
    }

    /// The key of `run`, whose answer the judge reads as `reading` names:
    /// the fields the module's account names, in that order.
    pub(crate) fn key(&self, run: &tlc::Run<'_>, reading: &str) -> Result<Key, FormalError> {
        let library = if run.tools.library.is_some() {
            "apalache"
        } else {
            "none"
        };
        let mut inputs = KeyInputs::of(Discharger::Tlc)
            .field("scheme", RUN_KEY_SCHEME.as_bytes())
            .field("judge", self.judge.as_bytes())
            .field("library", library.as_bytes())
            .field("module", run.module.as_bytes())
            .field("config", run.config_name.as_bytes())
            .field("graph", graph_asked(&run.graph).as_bytes())
            .field("reading", reading.as_bytes());
        for (name, bytes) in run.staged_files()? {
            inputs = inputs.field(
                &format!("file {}", name.to_string_lossy()),
                sha256_hex(&bytes).as_bytes(),
            );
        }
        Ok(inputs.key())
    }

    /// The line of each run this judgement made or read, in the order of
    /// their numbers: `judged`, or where its answer was read from; and
    /// forget them.
    pub fn said(&self) -> Vec<String> {
        let mut said =
            std::mem::take(&mut *self.said.lock().unwrap_or_else(PoisonError::into_inner));
        said.sort_by_key(|(run, _)| *run);
        said.into_iter().map(|(_, line)| line).collect()
    }

    fn say(&self, run: usize, line: String) {
        self.said
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((run, line));
    }

    /// `run`'s answer and what the judge read of it as `reading` names:
    /// read from the store where it holds one under the run's key, else
    /// `made` and kept where [`kept`] keeps it and `whole` says what was
    /// read is whole.
    fn recall<T: Serialize + DeserializeOwned>(
        &self,
        run: &tlc::Run<'_>,
        reading: &str,
        made: impl FnOnce() -> Result<(tlc::Answer, T), FormalError>,
        whole: impl FnOnce(&tlc::Answer, &T) -> bool,
    ) -> Result<(tlc::Answer, T), FormalError> {
        let key = self.key(run, reading)?;
        if let Some(held) = self.held::<T>(&key) {
            let number = progress::tlc_read(run.module, run.config_name, key.as_str());
            self.say(
                number,
                format!(
                    "{}: {}",
                    progress::run_named(number, run.module, run.config_name),
                    progress::read_from(key.as_str())
                ),
            );
            let answer = tlc::Answer {
                run: number,
                status: held.status,
                output: held.output,
                graph: None,
            };
            return Ok((answer, held.read));
        }
        let (answer, read) = made()?;
        let mut line = format!(
            "{}: judged",
            progress::run_named(answer.run, run.module, run.config_name)
        );
        if kept(&answer, run.resources) && whole(&answer, &read) {
            if let Err(problem) = self.keep(&key, run, &answer, &read) {
                line.push_str(&format!("; the store was not written: {problem}"));
            }
        }
        self.say(answer.run, line);
        Ok((answer, read))
    }

    /// The answer the store holds under `key`, where it holds one that is
    /// read as written: a verdict, with what the judge read of it.
    fn held<T: DeserializeOwned>(&self, key: &Key) -> Option<Held<T>> {
        let record = self.store.get(key, Discharger::Tlc)?;
        let status = i32::try_from(record.result.get("status")?.as_i64()?).ok()?;
        if !verdict(status) {
            return None;
        }
        let output = record.result.get("output")?.as_str()?.to_string();
        if sha256_hex(output.as_bytes()) != record.output_sha256 {
            return None;
        }
        let read = serde_json::from_value(record.result.get("read")?.clone()).ok()?;
        Some(Held {
            status,
            output,
            read,
        })
    }

    /// Keep `answer` of `run`, and `read`, what the judge read of it, under
    /// `key`.
    fn keep<T: Serialize>(
        &self,
        key: &Key,
        run: &tlc::Run<'_>,
        answer: &tlc::Answer,
        read: &T,
    ) -> Result<(), String> {
        let read = serde_json::to_value(read).map_err(|e| e.to_string())?;
        let counts: BTreeMap<String, u64> = answer
            .distinct_states()
            .map(|states| ("distinct_states".to_string(), states))
            .into_iter()
            .collect();
        let record = Conclusion {
            key,
            discharger: Discharger::Tlc,
            subject: &format!("{} under {}", run.module, run.config_name),
            tool: self.tool.clone(),
            counts,
            output: answer.output.as_bytes(),
            result: serde_json::json!({
                "status": answer.status,
                "output": answer.output,
                "read": read,
            }),
        }
        .written_by(&self.generator);
        self.store.put(&record).map(|_| ())
    }
}

/// Refuse a store of runs to a generator whose digest of its sources is
/// `generator` where it carries none
/// (`crate::generator_witness::DIGEST_UNAVAILABLE`): the judge's digest a
/// key holds would then not tell this generator from another that carries
/// none, so a run one kept could be read by the other, whose answer could
/// differ.
fn witnessed(generator: &str) -> Result<(), FormalError> {
    if generator == crate::generator_witness::DIGEST_UNAVAILABLE {
        return Err(FormalError::ToolUnavailable {
            tool: "the store of runs".to_string(),
            detail: "this sce-codegen carries no digest of its sources, so a run it kept \
                     could not be told from one another judge kept; judge without --stored"
                .to_string(),
        });
    }
    Ok(())
}

/// Whether `status` is one of TLC's verdicts: every property held, or a
/// behaviour breaks a safety or a liveness property.
fn verdict(status: i32) -> bool {
    matches!(status, tlc::HOLDS | tlc::SAFETY | tlc::LIVENESS)
}

/// Whether `answer`, of a run given `resources`, is kept: a run that holds,
/// or a violation found by one worker, whose every part is a function of the
/// run's key; never a result that is no verdict.
pub(crate) fn kept(answer: &tlc::Answer, resources: tlc::Resources) -> bool {
    match answer.status {
        tlc::HOLDS => true,
        tlc::SAFETY | tlc::LIVENESS => resources.workers.get() == 1,
        _ => false,
    }
}

/// The graph a run asks TLC to write, as its key holds it.
fn graph_asked(graph: &tlc::Graph) -> String {
    match graph {
        tlc::Graph::Unasked => "unasked".to_string(),
        tlc::Graph::Whole => "whole".to_string(),
        tlc::Graph::Labelled(labels) => format!("labelled {}", labels.join(" ")),
    }
}

/// The answer of `run`, a run that asks TLC for no graph
/// ([`tlc::run`]), read from `stored` where it is asked and holds one.
pub(crate) fn answer(
    stored: Option<&RunStore>,
    run: &tlc::Run<'_>,
) -> Result<tlc::Answer, FormalError> {
    match stored {
        Some(stored) if run.graph == tlc::Graph::Unasked => stored
            .recall(
                run,
                ANSWER,
                || tlc::run(run).map(|answer| (answer, ())),
                |_, _| true,
            )
            .map(|(answer, ())| answer),
        _ => tlc::run(run),
    }
}

/// The answer of `run` and what the judge read of the graph it asked TLC to
/// write, as `reading` names, `made` by running it: read from `stored`
/// where it is asked and holds one, else made and kept where `whole` says
/// what was read is whole.
pub(crate) fn recalled<T: Serialize + DeserializeOwned>(
    stored: Option<&RunStore>,
    run: &tlc::Run<'_>,
    reading: &str,
    made: impl FnOnce() -> Result<(tlc::Answer, T), FormalError>,
    whole: impl FnOnce(&tlc::Answer, &T) -> bool,
) -> Result<(tlc::Answer, T), FormalError> {
    match stored {
        Some(stored) => stored.recall(run, reading, made, whole),
        None => made(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::cell::Cell;
    use std::num::NonZeroUsize;

    use crate::formal::WorkDir;

    /// The tools a run names; no test here starts one.
    fn tools() -> tlc::Tools<'static> {
        tlc::Tools {
            java: Path::new("java"),
            jar: Path::new("tla2tools.jar"),
            library: None,
        }
    }

    /// `workers` processors and four gigabytes.
    fn resources(workers: usize) -> tlc::Resources {
        tlc::Resources {
            workers: NonZeroUsize::new(workers).expect("one at least"),
            memory: tlc::Memory::of_total(4096),
        }
    }

    /// A store of runs under `dir`, of the judge whose digest is `judge`.
    fn store_of(dir: &Path, judge: &str) -> RunStore {
        RunStore::of_judge(
            &"0".repeat(64),
            Store::at(dir),
            judge.to_string(),
            discharge::Tool {
                name: "tla2tools".to_string(),
                version: "1.8.0".to_string(),
                sha256: "e".repeat(64),
            },
        )
    }

    /// A directory of the modules a run reads: `M` and `Props`.
    fn sources() -> WorkDir {
        let dir = WorkDir::new("test-run-store").expect("a working directory");
        for (name, text) in [
            ("M.tla", "---- MODULE M ----\nVARIABLE x\n====\n"),
            (
                "Props.tla",
                "---- MODULE Props ----\nEXTENDS M\nP == x = 0\n====\n",
            ),
        ] {
            std::fs::write(dir.path().join(name), text).expect("written");
        }
        dir
    }

    /// The run of `Props` under `config` over `sources`.
    fn run_of<'a>(
        sources: &'a Path,
        config: &'a str,
        extra: &'a [(String, String)],
        resources: tlc::Resources,
    ) -> tlc::Run<'a> {
        tlc::Run {
            tools: tools(),
            sources,
            module: "Props",
            config_name: "Props.cfg",
            config_text: config,
            extra,
            resources,
            graph: tlc::Graph::Unasked,
        }
    }

    /// An answer of `status` that says `output`.
    fn answer_of(status: i32, output: &str) -> tlc::Answer {
        tlc::Answer {
            run: progress::tlc_started("Props", "Props.cfg"),
            status,
            output: output.to_string(),
            graph: None,
        }
    }

    /// A run of `run`, read as no graph, whose answer `made` gives when it
    /// is made; how many times it was made is counted in `count`.
    fn recall_with(
        store: &RunStore,
        run: &tlc::Run<'_>,
        count: &Cell<usize>,
        made: impl FnOnce() -> Result<tlc::Answer, FormalError>,
    ) -> tlc::Answer {
        recalled(
            Some(store),
            run,
            ANSWER,
            || {
                count.set(count.get() + 1);
                made().map(|answer| (answer, ()))
            },
            |_, _| true,
        )
        .expect("answered")
        .0
    }

    /// docs/adr/0230, D2: a run is keyed by the judge, whether TLC is given
    /// Apalache's modules, the module and the configuration's name, the graph
    /// asked and how it is read, and every file it is staged with, the
    /// configuration among them; not by the processors or the memory it is
    /// given, nor by a file written over one of the same bytes. Turns red if
    /// any of these is left out of the key, or a resource put in.
    #[test]
    fn a_run_is_keyed_by_what_its_answer_is_a_function_of() {
        let dir = sources();
        let store = store_of(dir.path(), "judge-a");
        let config = "SPECIFICATION Spec\nINVARIANT P\n";
        let key = |run: &tlc::Run<'_>, reading: &str| store.key(run, reading).expect("a key");
        let base = key(&run_of(dir.path(), config, &[], resources(1)), ANSWER);
        assert_eq!(
            base,
            key(&run_of(dir.path(), config, &[], resources(8)), ANSWER),
            "the workers are no part of the key"
        );
        let mut more_memory = resources(1);
        more_memory.memory = tlc::Memory::of_total(16384);
        assert_eq!(
            base,
            key(&run_of(dir.path(), config, &[], more_memory), ANSWER),
            "the memory is no part of the key"
        );
        let same = [(
            "M.tla".to_string(),
            "---- MODULE M ----\nVARIABLE x\n====\n".to_string(),
        )];
        assert_eq!(
            base,
            key(&run_of(dir.path(), config, &same, resources(1)), ANSWER),
            "a file written over one of the same bytes is the same file"
        );
        let other_judge = store_of(dir.path(), "judge-b");
        let library = Path::new("apalache");
        let mut with_library = run_of(dir.path(), config, &[], resources(1));
        with_library.tools.library = Some(library);
        let mut other_module = run_of(dir.path(), config, &[], resources(1));
        other_module.module = "M";
        let mut other_config_name = run_of(dir.path(), config, &[], resources(1));
        other_config_name.config_name = "Other.cfg";
        let mut with_graph = run_of(dir.path(), config, &[], resources(1));
        with_graph.graph = tlc::Graph::Labelled(vec!["Holds1".to_string()]);
        let other = [(
            "M.tla".to_string(),
            "---- MODULE M ----\nVARIABLE y\n====\n".to_string(),
        )];
        let moved = [
            (
                "the judge",
                other_judge
                    .key(&run_of(dir.path(), config, &[], resources(1)), ANSWER)
                    .expect("a key"),
            ),
            ("Apalache's modules", key(&with_library, ANSWER)),
            ("the module", key(&other_module, ANSWER)),
            ("the configuration's name", key(&other_config_name, ANSWER)),
            ("the graph asked", key(&with_graph, ANSWER)),
            (
                "how the answer is read",
                key(&run_of(dir.path(), config, &[], resources(1)), "labelled"),
            ),
            (
                "the configuration",
                key(
                    &run_of(dir.path(), "SPECIFICATION Spec\n", &[], resources(1)),
                    ANSWER,
                ),
            ),
            (
                "a module written over",
                key(&run_of(dir.path(), config, &other, resources(1)), ANSWER),
            ),
        ];
        for (what, moved) in moved {
            assert_ne!(base, moved, "{what} is part of the key");
        }
        std::fs::write(
            dir.path().join("Props.tla"),
            "---- MODULE Props ----\nEXTENDS M\nP == x = 1\n====\n",
        )
        .expect("written");
        assert_ne!(
            base,
            key(&run_of(dir.path(), config, &[], resources(1)), ANSWER),
            "a module of the sources is part of the key"
        );
    }

    /// docs/adr/0230, D4 and D7: a run that holds is kept, and the same run
    /// asked again is read from the store, not made, with its status and
    /// what TLC printed, and said to be read under its key; the first is said
    /// to be judged. Turns red if a stored answer is not read back, is read
    /// back otherwise than it was given, or the report does not say which.
    #[test]
    fn a_run_that_holds_is_read_from_the_store_the_second_time() {
        let dir = sources();
        let root = WorkDir::new("test-run-store-kept").expect("a working directory");
        let store = store_of(root.path(), "judge-a");
        let config = "SPECIFICATION Spec\nINVARIANT P\n";
        let run = run_of(dir.path(), config, &[], resources(4));
        let count = Cell::new(0);
        let first = recall_with(&store, &run, &count, || {
            Ok(answer_of(tlc::HOLDS, "No error has been found.\n"))
        });
        let second = recall_with(&store, &run, &count, || {
            Ok(answer_of(tlc::HOLDS, "a second run"))
        });
        assert_eq!(count.get(), 1, "the second is read, not made");
        assert_eq!(second.status, tlc::HOLDS);
        assert_eq!(second.output, first.output);
        assert_ne!(second.run, first.run, "a read is numbered as a run");
        let key = store.key(&run, ANSWER).expect("a key");
        let said = store.said();
        assert_eq!(said.len(), 2, "{said:?}");
        assert!(said[0].ends_with(": judged"), "{said:?}");
        assert!(
            said[1].ends_with(&format!(": read from the store under {}", key.as_str())),
            "{said:?}"
        );
        assert!(
            said[1].contains("module Props, configuration Props.cfg"),
            "{said:?}"
        );
        assert!(store.said().is_empty(), "what was said is said once");
        let other = store_of(root.path(), "judge-b");
        recall_with(&other, &run, &count, || {
            Ok(answer_of(tlc::HOLDS, "No error has been found.\n"))
        });
        assert_eq!(
            count.get(),
            2,
            "another judge reads none of this one's runs"
        );
    }

    /// docs/adr/0230, D4: no result that is no verdict is kept: a status
    /// that is neither a property held nor one broken, a run that could not
    /// be made, or a graph not read whole; nor a violation found with more
    /// than one worker, whose behaviour the order of the threads chose; a
    /// violation found with one worker is kept. Turns red if any of these is
    /// kept, so read back for a run whose answer could differ, or the
    /// violation of one worker is not.
    #[test]
    fn only_an_answer_that_is_a_function_of_its_key_is_kept() {
        let dir = sources();
        let root = WorkDir::new("test-run-store-kept").expect("a working directory");
        let store = store_of(root.path(), "judge-a");
        let config = "SPECIFICATION Spec\nINVARIANT P\n";
        let twice = |run: &tlc::Run<'_>, status: i32| {
            let count = Cell::new(0);
            for _ in 0..2 {
                recall_with(&store, run, &count, || Ok(answer_of(status, "said")));
            }
            count.get()
        };
        let parsed = run_of(dir.path(), "SPECIFICATION A\n", &[], resources(1));
        assert_eq!(twice(&parsed, tlc::SANY_REFUSED), 2, "a refusal of SANY");
        let many = run_of(dir.path(), "SPECIFICATION B\n", &[], resources(4));
        assert_eq!(twice(&many, tlc::SAFETY), 2, "a violation of four workers");
        let one = run_of(dir.path(), "SPECIFICATION C\n", &[], resources(1));
        assert_eq!(twice(&one, tlc::SAFETY), 1, "a violation of one worker");
        let live = run_of(dir.path(), "SPECIFICATION D\n", &[], resources(1));
        assert_eq!(
            twice(&live, tlc::LIVENESS),
            1,
            "a liveness violation of one"
        );
        let failed = run_of(dir.path(), "SPECIFICATION E\n", &[], resources(1));
        let made = Cell::new(0);
        for _ in 0..2 {
            let answered = recalled::<()>(
                Some(&store),
                &failed,
                ANSWER,
                || {
                    made.set(made.get() + 1);
                    Err(FormalError::ToolUnavailable {
                        tool: "TLC".to_string(),
                        detail: "out of memory".to_string(),
                    })
                },
                |_, _| true,
            );
            assert!(answered.is_err(), "a run that failed fails");
        }
        assert_eq!(made.get(), 2, "a run that could not be made");
        let unread = run_of(dir.path(), config, &[], resources(1));
        let read = Cell::new(0);
        for _ in 0..2 {
            recalled(
                Some(&store),
                &unread,
                "labelled",
                || {
                    read.set(read.get() + 1);
                    Ok((answer_of(tlc::HOLDS, "said"), 3_u32))
                },
                |_, _| false,
            )
            .expect("answered");
        }
        assert_eq!(read.get(), 2, "a graph not read whole");
        assert!(kept(&answer_of(tlc::HOLDS, ""), resources(4)));
        assert!(!kept(&answer_of(tlc::SAFETY, ""), resources(2)));
        assert!(kept(&answer_of(tlc::SAFETY, ""), resources(1)));
        assert!(!kept(&answer_of(tlc::SANY_REFUSED, ""), resources(1)));
    }

    /// docs/adr/0230, D4: what the judge read of a graph is kept beside the
    /// answer and read back as it was. Turns red if the reading is lost or
    /// read back otherwise.
    #[test]
    fn what_the_judge_read_is_read_back_with_the_answer() {
        let dir = sources();
        let root = WorkDir::new("test-run-store-kept").expect("a working directory");
        let store = store_of(root.path(), "judge-a");
        let run = run_of(dir.path(), "SPECIFICATION Spec\n", &[], resources(2));
        let read: Result<Vec<bool>, String> = Ok(vec![true, false]);
        let first = recalled(
            Some(&store),
            &run,
            "labelled",
            || Ok((answer_of(tlc::HOLDS, "said"), read.clone())),
            |_, _| true,
        )
        .expect("answered");
        let (_, again) = recalled::<Result<Vec<bool>, String>>(
            Some(&store),
            &run,
            "labelled",
            || panic!("the run is read from the store"),
            |_, _| true,
        )
        .expect("answered");
        assert_eq!(again, first.1);
    }

    /// docs/adr/0230, D2: a generator that carries no digest of its sources
    /// is refused a store of runs, and one that carries one is not. Turns
    /// red if a judge that cannot name itself reads or keeps a run.
    #[test]
    fn a_judge_that_cannot_name_itself_keeps_no_run() {
        assert!(matches!(
            witnessed(crate::generator_witness::DIGEST_UNAVAILABLE),
            Err(FormalError::ToolUnavailable { .. })
        ));
        assert!(witnessed(&"0".repeat(64)).is_ok());
    }

    /// docs/adr/0230, D7: what a judgement said of its runs is in the order
    /// of their numbers, whichever finished first. Turns red if the lines
    /// are given in the order they were said.
    #[test]
    fn the_runs_are_said_in_the_order_of_their_numbers() {
        let root = WorkDir::new("test-run-store-kept").expect("a working directory");
        let store = store_of(root.path(), "judge-a");
        store.say(7, "seven".to_string());
        store.say(3, "three".to_string());
        store.say(5, "five".to_string());
        assert_eq!(store.said(), ["three", "five", "seven"]);
    }
}
