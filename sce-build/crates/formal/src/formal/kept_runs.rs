// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The runs of TLC and of Apalache a lane keeps, each by what its answer is a
//! function of (docs/adr/0250): a judgement of a models manifest given their
//! directory reads what a run of the lane before it made, and says so, and
//! makes the others or names them.
//!
//! The directory is the lane's, laid out as `scripts/lib/kept_runs.py`, which
//! fetches, shares out and joins what it holds, lays it out: `store/`, the
//! records there are; `plan/`, what a judgement that plans leaves; `made/`,
//! what one that makes a part of the runs does. The two read each other's
//! records, so what a record holds ([`Record`]) is one form in both.
//!
//! A run's key ([`tlc_key`], [`apalache_key`]) names each tool it was made with by
//! its version and the digest it is admitted by, every argument the tool was
//! given and every file it was staged with, by its name and the sha256 of its
//! bytes, the classes the judge gives TLC among them. The arguments are those
//! of the run's own command (`tlc::java_command`, `apalache::command`), written with
//! one word for each place of this machine and with one processor and the least
//! memory, so an argument added there is in the key without a word here. The
//! generator is no part of it: it writes the files and the arguments, which
//! are, and reads the answer, which is read again each time from the whole
//! output a record holds.
//!
//! What is kept ([`answered`]) is an answer that is a function of the key. The
//! processors are no part of the key and choose which of several violations is
//! found first, so a violation is kept of a run with one worker alone, and what
//! one worker answered may be read for a run given more, never the converse:
//! only one worker's search tells its depth (`super::models::run_resources`).
//!
//! The store `super::run_store` is another: a developer's own, of a judgement of
//! properties, keyed by the digest of the generator besides.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use serde::{Deserialize, Serialize};

use super::discharge::sha256_hex;
use super::iteration::Reader;
use super::toolchain::{self, Toolchain};
use super::{apalache, progress, tlc, FormalError};

/// The form of a key and of a record, `FORMAT` of scripts/lib/kept_runs.py.
const FORMAT: u64 = 1;

/// Stands for a place of the machine in the arguments of a run's key: the
/// directory it is staged in, and each tool's own.
const WORK: &str = "work";
const JAR: &str = "tla2tools.jar";
const LIBRARY: &str = "apalache";

/// Stands where a run's key does in the line of a unit, whose runs are not
/// known before it is judged, `UNIT` of scripts/lib/kept_runs.py.
const OF_A_UNIT: &str = "-";

/// What a part leaves where a run made again answered otherwise than its
/// record, `UNSOUND` of scripts/lib/kept_runs.py.
const UNSOUND: &str = "unsound.json";

/// The run of the lane a record is made at, as the lane names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MadeAt {
    pub run: String,
    pub commit: String,
    /// The day, as `YYYY-MM-DD`.
    pub day: String,
}

/// Read `RUN,COMMIT,DAY` ([`MadeAt`]).
pub fn made_at_spec(text: &str) -> Result<MadeAt, String> {
    match text.split(',').collect::<Vec<_>>()[..] {
        [run, commit, day] if !run.is_empty() && !commit.is_empty() && !day.is_empty() => {
            Ok(MadeAt {
                run: run.to_string(),
                commit: commit.to_string(),
                day: day.to_string(),
            })
        }
        _ => Err(format!("{text:?} is no RUN,COMMIT,DAY")),
    }
}

/// One run a lane keeps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Record {
    format: u64,
    key: String,
    /// What the run is called from one state of the models to the next, by
    /// which a plan knows how long it took under another key.
    name: String,
    /// The unit of the manifest it was made for.
    unit: String,
    status: i32,
    seconds: u64,
    workers: usize,
    /// What a run made again is held to beside its status ([`told`]).
    answer: String,
    output: String,
    output_sha256: String,
    made: MadeAt,
}

/// The tool a run is of, with what it is a key of.
#[derive(Serialize)]
struct Tool {
    digest: String,
    version: String,
}

/// What a key is the digest of, in the spelling `key_of` of
/// scripts/lib/kept_runs.py gives it: the fields in the order of their names,
/// with nothing between them.
#[derive(Serialize)]
struct Given {
    arguments: Vec<String>,
    files: BTreeMap<String, String>,
    format: u64,
    tools: BTreeMap<&'static str, Tool>,
}

impl Given {
    fn key(&self) -> Result<String, FormalError> {
        serde_json::to_string(self)
            .map(|text| sha256_hex(text.as_bytes()))
            .map_err(|e| unwritten(Path::new("the key of a run"), &e.to_string()))
    }
}

/// The tools of a run by their pins: TLC, or Apalache, and the Java runtime
/// each runs on, and Apalache for a run of TLC that is given its modules.
fn tools_of(pins: &Toolchain, with_tlc: bool, with_apalache: bool) -> BTreeMap<&'static str, Tool> {
    let mut tools = BTreeMap::from([(
        "java",
        Tool {
            version: pins.java.version.clone(),
            digest: pins.java.sha256.clone(),
        },
    )]);
    if with_tlc {
        tools.insert(
            "tlc",
            Tool {
                version: pins.tlc.version.clone(),
                digest: pins.tlc_build().digest(),
            },
        );
    }
    if with_apalache {
        tools.insert(
            "apalache",
            Tool {
                version: pins.apalache.version.clone(),
                digest: pins.apalache.sha256.clone(),
            },
        );
    }
    tools
}

fn arguments_of(command: &std::process::Command) -> Vec<String> {
    command
        .get_args()
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect()
}

fn digests_of(
    files: impl IntoIterator<Item = (std::ffi::OsString, Vec<u8>)>,
) -> BTreeMap<String, String> {
    files
        .into_iter()
        .map(|(name, bytes)| (name.to_string_lossy().into_owned(), sha256_hex(&bytes)))
        .collect()
}

/// The key of `run`, a run of the TLC `pins` pins.
fn tlc_key(pins: &Toolchain, run: &tlc::Run<'_>) -> Result<String, FormalError> {
    let nominal = tlc::Run {
        tools: tlc::Tools {
            java: Path::new("java"),
            jar: Path::new(JAR),
            library: run.tools.library.map(|_| Path::new(LIBRARY)),
        },
        sources: run.sources,
        module: run.module,
        config_name: run.config_name,
        config_text: run.config_text,
        extra: run.extra,
        resources: tlc::Resources::least(),
        graph: run.graph.clone(),
    };
    let mut files = digests_of(run.staged_files()?);
    for (name, source) in tlc::judges_classes(run) {
        files.insert(name.to_string(), sha256_hex(source.as_bytes()));
    }
    Given {
        arguments: arguments_of(&tlc::java_command(&nominal, Path::new(WORK))?),
        files,
        format: FORMAT,
        tools: tools_of(pins, true, run.tools.library.is_some()),
    }
    .key()
}

/// The key of `run`, a run of the Apalache `pins` pins.
fn apalache_key(pins: &Toolchain, run: &apalache::Run<'_>) -> Result<String, FormalError> {
    let (staged, beside) = apalache::written_beside(run)?;
    let files = super::staged_files(run.sources, &beside, Reader::Checker)?;
    Given {
        arguments: arguments_of(&apalache::command(
            run,
            &staged,
            Path::new(WORK),
            std::ffi::OsStr::new(""),
        )),
        files: digests_of(files),
        format: FORMAT,
        tools: tools_of(pins, false, true),
    }
    .key()
}

/// Whether `answer`, of a run of TLC given `workers`, is a function of its key: a
/// run that holds, and of one worker a violation too, or a successor state TLC
/// could not complete, which an incomplete run is judged by.
fn answered(answer: &tlc::Answer, workers: usize) -> bool {
    match answer.status {
        tlc::HOLDS => true,
        tlc::SAFETY | tlc::LIVENESS => workers == 1,
        tlc::ENDED_BY_SIGNAL | tlc::SANY_REFUSED => false,
        _ => workers == 1 && tlc::unassigned_variables(&answer.output).is_some(),
    }
}

/// What a run of TLC made again is held to beside its status: the states it
/// found, and what it found broken or incomplete.
fn told(answer: &tlc::Answer) -> String {
    let states = answer
        .distinct_states()
        .map(|states| format!("{states} distinct states"));
    let broken = tlc::violation(&answer.output);
    let left = tlc::unassigned_variables(&answer.output)
        .map(|variables| format!("left unassigned: {}", variables.join(", ")));
    [states, broken, left]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("; ")
}

/// A run as the store is asked for it.
struct Asked {
    key: String,
    /// The run's name, the unit it is made for first.
    name: String,
    unit: String,
    workers: usize,
}

/// What a run answered, of either tool, as it is kept.
struct Ended<'a> {
    status: i32,
    output: &'a str,
    answer: String,
}

/// What a judgement knows of the unit it is in.
#[derive(Default)]
struct State {
    unit: String,
    /// How many runs of the unit were given each name: a name given again is
    /// told from the first by its place.
    names: BTreeMap<String, usize>,
    /// The key of a run the unit asked for and the store does not hold.
    missing: Option<String>,
    said: Vec<String>,
    contradicted: Vec<String>,
}

/// The runs a lane keeps, as one judgement reads and writes them.
pub struct KeptRuns {
    pins: Toolchain,
    store: PathBuf,
    again: PathBuf,
    /// Where the judgement leaves what it did: the plan, or what it made.
    left: PathBuf,
    /// The run of the lane this is, where the judgement makes what the store
    /// does not hold; none where it plans, and starts no tool for one.
    made_at: Option<MadeAt>,
    state: Mutex<State>,
}

/// Why `what` could not be written.
fn unwritten(what: &Path, why: &str) -> FormalError {
    FormalError::ToolUnavailable {
        tool: "the runs a lane keeps".to_string(),
        detail: format!("cannot write {}: {why}", what.display()),
    }
}

impl KeptRuns {
    /// The runs kept under `dir`: a judgement at `made_at` makes those the store
    /// lacks, one at none names their units. What the judgement leaves is left
    /// anew.
    pub fn at(dir: &Path, made_at: Option<MadeAt>) -> Result<Self, FormalError> {
        let kept = Self {
            pins: toolchain::pinned(),
            store: dir.join("store"),
            again: dir.join("plan").join("again"),
            left: dir.join(if made_at.is_some() { "made" } else { "plan" }),
            made_at,
            state: Mutex::default(),
        };
        std::fs::create_dir_all(&kept.left).map_err(|e| unwritten(&kept.left, &e.to_string()))?;
        let lists: &[&str] = if kept.made_at.is_some() {
            &["named", "judged"]
        } else {
            &["named", "read", "missing"]
        };
        for list in lists {
            let path = kept.left.join(list);
            std::fs::write(&path, "").map_err(|e| unwritten(&path, &e.to_string()))?;
        }
        Ok(kept)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Add `<key> <name>` to the list `list` of what the judgement leaves.
    fn list(&self, list: &str, key: &str, name: &str) -> Result<(), FormalError> {
        let path = self.left.join(list);
        std::fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(&path)
            .and_then(|mut file| file.write_all(format!("{key} {name}\n").as_bytes()))
            .map_err(|e| unwritten(&path, &e.to_string()))
    }

    /// Write `value` as the file `name` of what the judgement leaves, whole or not
    /// at all: a part that is cut leaves no half of a record.
    fn put(&self, name: &str, value: &impl Serialize) -> Result<(), FormalError> {
        let path = self.left.join(name);
        let beside = self.left.join(format!(".{name}.{}", std::process::id()));
        serde_json::to_string(value)
            .map_err(|e| e.to_string())
            .and_then(|text| {
                std::fs::write(&beside, format!("{text}\n")).map_err(|e| e.to_string())
            })
            .and_then(|()| std::fs::rename(&beside, &path).map_err(|e| e.to_string()))
            .map_err(|why| unwritten(&path, &why))
    }

    /// Whether the judgement makes what the store does not hold.
    pub fn makes(&self) -> bool {
        self.made_at.is_some()
    }

    /// Say that the runs asked for from here on are those of `unit`.
    pub fn enter(&self, unit: &str) {
        let mut state = self.state();
        state.unit = unit.to_string();
        state.names.clear();
        state.missing = None;
    }

    /// Whether the unit entered last asked for a run the store does not hold,
    /// so that nothing is judged of it here.
    pub fn is_missing(&self) -> bool {
        self.state().missing.is_some()
    }

    /// Leave the unit entered last as judged, or, where it asked for a run the
    /// store does not hold, as missing.
    pub fn leave(&self) -> Result<(), FormalError> {
        let (unit, missing) = {
            let state = self.state();
            (state.unit.clone(), state.missing.is_some())
        };
        match (missing, self.makes()) {
            (true, _) => self.list("missing", OF_A_UNIT, &unit),
            (false, true) => self.list("judged", OF_A_UNIT, &unit),
            (false, false) => Ok(()),
        }
    }

    /// A line for each run read since this was asked last, with the run of the
    /// lane it was made at.
    pub fn said(&self) -> Vec<String> {
        std::mem::take(&mut self.state().said)
    }

    /// Why each run made again since this was asked last did not answer what
    /// its record says.
    pub fn contradicted(&self) -> Vec<String> {
        std::mem::take(&mut self.state().contradicted)
    }

    /// Name the run of `key`, of `workers`, that checks `what`, in the unit
    /// entered last.
    fn asked(&self, key: String, what: &str, workers: usize) -> Result<Asked, FormalError> {
        let (unit, name) = {
            let mut state = self.state();
            let place = state.names.entry(what.to_string()).or_insert(0);
            *place += 1;
            let what = match *place {
                1 => what.to_string(),
                place => format!("{what} ({place})"),
            };
            (state.unit.clone(), format!("{}: {what}", state.unit))
        };
        self.list("named", &key, &name)?;
        Ok(Asked {
            key,
            name,
            unit,
            workers,
        })
    }

    /// The record of `key` in `store`, where there is one and it is whole.
    fn held(store: &Path, key: &str) -> Option<Record> {
        let text = std::fs::read_to_string(store.join(format!("{key}.json"))).ok()?;
        serde_json::from_str::<Record>(&text).ok().filter(|record| {
            record.format == FORMAT
                && record.key == key
                && record.output_sha256 == sha256_hex(record.output.as_bytes())
        })
    }

    /// The record that answers `asked`, said as read; none where the store holds
    /// none, and where the run is one the plan has made again.
    fn read(&self, asked: &Asked) -> Result<Option<Record>, FormalError> {
        if self.makes() && self.again.join(format!("{}.json", asked.key)).is_file() {
            return Ok(None);
        }
        let Some(record) = Self::held(&self.store, &asked.key)
            .filter(|record| record.workers == 1 || asked.workers > 1)
        else {
            return Ok(None);
        };
        if !self.makes() {
            self.list("read", &asked.key, &asked.name)?;
        }
        let MadeAt { run, commit, day } = &record.made;
        self.state().said.push(format!(
            "{}: read, it was made at run {run}, {}, {day}",
            asked.name,
            commit.get(..10).unwrap_or(commit)
        ));
        Ok(Some(record))
    }

    /// Refuse to judge the unit of `asked`, whose run the store does not hold,
    /// where the judgement plans.
    fn miss(&self, asked: &Asked) -> FormalError {
        self.state().missing = Some(asked.key.clone());
        FormalError::ToolUnavailable {
            tool: "the runs a lane keeps".to_string(),
            detail: format!("{} has no record", asked.name),
        }
    }

    /// Keep what the run of `asked`, started at `started`, answered, held first to
    /// the record of it where the plan has it made again.
    fn keep(
        &self,
        asked: Asked,
        started: Instant,
        ended: Ended<'_>,
        made: &MadeAt,
    ) -> Result<(), FormalError> {
        if let Some(record) = Self::held(&self.again, &asked.key) {
            if (record.status, &record.answer) != (ended.status, &ended.answer) {
                let says = format!(
                    "run {}, {} ended with {} and said {:?}; run {} ended with {} and said {:?}",
                    record.made.run,
                    record.made.day,
                    record.status,
                    record.answer,
                    made.run,
                    ended.status,
                    ended.answer
                );
                self.put(
                    UNSOUND,
                    &BTreeMap::from([
                        ("key", asked.key.as_str()),
                        ("name", asked.name.as_str()),
                        ("says", says.as_str()),
                    ]),
                )?;
                self.state().contradicted.push(format!(
                    "{}: made again, the run did not answer what its record says: {says}",
                    asked.name
                ));
            }
        }
        self.put(
            &format!("{}.json", asked.key),
            &Record {
                format: FORMAT,
                output_sha256: sha256_hex(ended.output.as_bytes()),
                key: asked.key,
                name: asked.name,
                unit: asked.unit,
                status: ended.status,
                seconds: started.elapsed().as_secs() + 1,
                workers: asked.workers,
                answer: ended.answer,
                output: ended.output.to_string(),
                made: made.clone(),
            },
        )
    }

    /// The answer of `run`, a run of TLC that asks for no graph, read or made.
    fn tlc(&self, run: &tlc::Run<'_>) -> Result<tlc::Answer, FormalError> {
        let asked = self.asked(
            tlc_key(&self.pins, run)?,
            &format!("module {}, configuration {}", run.module, run.config_name),
            run.resources.workers.get(),
        )?;
        if let Some(record) = self.read(&asked)? {
            return Ok(tlc::Answer {
                run: progress::tlc_read(run.module, run.config_name, &asked.key),
                status: record.status,
                output: record.output,
                graph: None,
            });
        }
        let Some(made) = &self.made_at else {
            return Err(self.miss(&asked));
        };
        let started = Instant::now();
        let answer = tlc::run(run)?;
        if answered(&answer, asked.workers) {
            let ended = Ended {
                status: answer.status,
                output: &answer.output,
                answer: told(&answer),
            };
            self.keep(asked, started, ended, made)?;
        }
        Ok(answer)
    }

    /// The answer of `run`, a run of Apalache, read or made.
    fn apalache(&self, run: &apalache::Run<'_>) -> Result<apalache::Answer, FormalError> {
        let asked = self.asked(
            apalache_key(&self.pins, run)?,
            &format!(
                "module {}, {} within {} step(s) from {} by {}",
                run.module,
                run.invariants.join(", "),
                run.length,
                run.init,
                run.next
            ),
            1,
        )?;
        if let Some(record) = self.read(&asked)? {
            return Ok(apalache::Answer {
                status: record.status,
                signal: None,
                output: record.output,
                given: run.memory,
            });
        }
        let Some(made) = &self.made_at else {
            return Err(self.miss(&asked));
        };
        let started = Instant::now();
        let answer = apalache::run(run)?;
        if matches!(answer.status, apalache::HOLDS | apalache::VIOLATED) {
            let ended = Ended {
                status: answer.status,
                output: &answer.output,
                answer: String::new(),
            };
            self.keep(asked, started, ended, made)?;
        }
        Ok(answer)
    }
}

/// The answer of `run`, a run of TLC that asks for no graph, by `kept` where the
/// judgement is given the runs a lane keeps.
pub(crate) fn tlc_run(
    kept: Option<&KeptRuns>,
    run: &tlc::Run<'_>,
) -> Result<tlc::Answer, FormalError> {
    match kept {
        // The answer of a run that writes a graph is not its output alone.
        Some(kept) if run.graph == tlc::Graph::Unasked => kept.tlc(run),
        _ => tlc::run(run),
    }
}

/// The answer of `run`, a run of Apalache, by `kept` where the judgement is given
/// the runs a lane keeps.
pub(crate) fn apalache_run(
    kept: Option<&KeptRuns>,
    run: &apalache::Run<'_>,
) -> Result<apalache::Answer, FormalError> {
    match kept {
        Some(kept) => kept.apalache(run),
        None => apalache::run(run),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::num::NonZeroUsize;

    use crate::formal::tlc::said;
    use crate::formal::WorkDir;

    fn made_at(run: &str) -> MadeAt {
        made_at_spec(&format!("{run},0123456789abcdef,2026-12-27")).expect("a run of the lane")
    }

    fn resources(workers: usize, megabytes: u64) -> tlc::Resources {
        tlc::Resources {
            workers: NonZeroUsize::new(workers).expect("one at least"),
            memory: tlc::Memory::of_total(megabytes),
        }
    }

    /// A directory of the one module a run reads.
    fn sources() -> WorkDir {
        let dir = WorkDir::new("test-kept-runs").expect("a working directory");
        std::fs::write(dir.path().join("M.tla"), "---- MODULE M ----\n====\n").expect("written");
        dir
    }

    fn run_of_tlc(sources: &Path) -> tlc::Run<'_> {
        tlc::Run {
            tools: tlc::Tools {
                java: Path::new("/opt/jdk/bin/java"),
                jar: Path::new("/opt/tlc/tla2tools.jar"),
                library: None,
            },
            sources,
            module: "M",
            config_name: "M.cfg",
            config_text: "INIT Init\n",
            extra: &[],
            resources: resources(1, 4096),
            graph: tlc::Graph::Unasked,
        }
    }

    fn run_of_apalache<'a>(sources: &'a Path, invariants: &'a [String]) -> apalache::Run<'a> {
        apalache::Run {
            tools: apalache::Tools {
                tool: Path::new("/opt/apalache/bin/apalache-mc"),
                java_home: Path::new("/opt/jdk"),
            },
            memory: tlc::Memory::of_total(4096),
            sources,
            extra: &[],
            module: "M",
            constants: "",
            init: "Init",
            next: "Next",
            invariants,
            length: 1,
            disabled: apalache::Disabled::Kept,
        }
    }

    /// Turns red if a key is spelled otherwise than `key_of` of
    /// scripts/lib/kept_runs.py spells it, whose answer of the same words this is.
    #[test]
    fn a_key_is_spelled_as_the_lanes_script_spells_it() {
        let tool = |version: &str, digest: &str| Tool {
            version: version.to_string(),
            digest: digest.to_string(),
        };
        let given = Given {
            arguments: ["-workers", "1", "M.tla"].map(str::to_string).to_vec(),
            files: [("M.tla", "dd"), ("M.cfg", "cc")]
                .map(|(name, digest)| (name.to_string(), digest.to_string()))
                .into(),
            format: 1,
            tools: BTreeMap::from([("tlc", tool("v", "bb")), ("java", tool("21", "aa"))]),
        };
        assert_eq!(
            given.key().expect("a key"),
            "581c390b43440b22cf8a57a05fae27d9999a06fb09a640a850d28022178cc7bc"
        );
    }

    /// Turns red if a key of a run of TLC holds a place of the machine, the
    /// processors or the memory, or leaves out a file the run is staged with, a
    /// thing the command is told, or the version or the digest of a tool.
    #[test]
    fn a_run_of_tlc_is_keyed_by_what_it_is_given_and_nothing_of_the_machine() {
        let dir = sources();
        let pins = toolchain::pinned();
        let key = |pins: &Toolchain, run: &tlc::Run<'_>| tlc_key(pins, run).expect("a key");
        let base = key(&pins, &run_of_tlc(dir.path()));

        let elsewhere = sources();
        let mut same = run_of_tlc(elsewhere.path());
        same.tools.java = Path::new("/home/other/java");
        same.tools.jar = Path::new("/home/other/tla2tools.jar");
        same.resources = resources(8, 16384);
        assert_eq!(base, key(&pins, &same), "the machine and what it gives");

        let beside = [("Beside.tla".to_string(), "beside".to_string())];
        let library = Path::new("/opt/apalache/modules");
        let mut moved = vec![
            ("the configuration", {
                let mut run = run_of_tlc(dir.path());
                run.config_text = "INIT Other\n";
                key(&pins, &run)
            }),
            ("a property, which TLC is told to check last", {
                let mut run = run_of_tlc(dir.path());
                run.config_text = "PROPERTY P\n";
                key(&pins, &run)
            }),
            ("a file written beside the modules", {
                let mut run = run_of_tlc(dir.path());
                run.extra = &beside;
                key(&pins, &run)
            }),
            ("the module checked", {
                let mut run = run_of_tlc(dir.path());
                run.module = "Beside";
                key(&pins, &run)
            }),
            ("Apalache's modules", {
                let mut run = run_of_tlc(dir.path());
                run.tools.library = Some(library);
                key(&pins, &run)
            }),
        ];
        let pin = |change: &dyn Fn(&mut Toolchain)| {
            let mut other = pins.clone();
            change(&mut other);
            key(&other, &run_of_tlc(dir.path()))
        };
        moved.extend([
            ("TLC", pin(&|pins| pins.tlc.version.push('1'))),
            ("the bytes of TLC", pin(&|pins| pins.tlc.sha256.push('1'))),
            ("Java", pin(&|pins| pins.java.version.push('1'))),
            ("the bytes of Java", pin(&|pins| pins.java.sha256.push('1'))),
        ]);
        std::fs::write(dir.path().join("M.tla"), "---- MODULE M ----\n\n====\n").expect("written");
        moved.push(("a module", key(&pins, &run_of_tlc(dir.path()))));
        for (what, key) in &moved {
            assert_ne!(base, *key, "{what} moves the key");
        }
        // Apalache's pin is in the key of a run of TLC that reads its modules alone.
        let mut other = pins.clone();
        other.apalache.version.push('1');
        assert_eq!(base, key(&other, &run_of_tlc(elsewhere.path())));
        let mut with_library = run_of_tlc(elsewhere.path());
        with_library.tools.library = Some(library);
        assert_ne!(key(&pins, &with_library), key(&other, &with_library));
    }

    /// The same of a run of Apalache.
    #[test]
    fn a_run_of_apalache_is_keyed_by_what_it_is_given_and_nothing_of_the_machine() {
        let dir = sources();
        let pins = toolchain::pinned();
        let safe = ["Safe".to_string()];
        let other_invariant = ["Other".to_string()];
        let key =
            |pins: &Toolchain, run: &apalache::Run<'_>| apalache_key(pins, run).expect("a key");
        let base = key(&pins, &run_of_apalache(dir.path(), &safe));

        let elsewhere = sources();
        let mut same = run_of_apalache(elsewhere.path(), &safe);
        same.tools.tool = Path::new("/home/other/apalache-mc");
        same.tools.java_home = Path::new("/home/other");
        same.memory = tlc::Memory::of_total(16384);
        assert_eq!(base, key(&pins, &same), "the machine and what it gives");

        let mut moved = vec![(
            "what it checks",
            key(&pins, &run_of_apalache(dir.path(), &other_invariant)),
        )];
        let mut change = |what, change: &dyn Fn(&mut apalache::Run<'_>)| {
            let mut run = run_of_apalache(dir.path(), &safe);
            change(&mut run);
            moved.push((what, key(&pins, &run)));
        };
        change("where it starts", &|run| run.init = "Start");
        change("its step", &|run| run.next = "Step");
        change("how far it goes", &|run| run.length = 2);
        change("what it leaves out", &|run| {
            run.disabled = apalache::Disabled::Discarded;
        });
        change("a constant its predicate gives", &|run| {
            run.constants = "CONSTANTS\n    Given = {}\n";
        });
        for pin in [
            |pins: &mut Toolchain| pins.apalache.version.push('1'),
            |pins: &mut Toolchain| pins.apalache.sha256.push('1'),
            |pins: &mut Toolchain| pins.java.version.push('1'),
        ] {
            let mut other = pins.clone();
            pin(&mut other);
            moved.push(("a pin", key(&other, &run_of_apalache(dir.path(), &safe))));
        }
        for (what, key) in moved {
            assert_ne!(base, key, "{what} moves the key");
        }
    }

    /// Turns red if an answer is kept that is no function of the key, or none
    /// that is.
    #[test]
    fn an_answer_the_key_does_not_decide_is_not_kept() {
        let incomplete = said::message(
            tlc::code::STATE_NOT_COMPLETELY_SPECIFIED_NEXT,
            1,
            "Successor state is not completely specified by action Step of the next-state relation. \
             The following variable is not defined: x.\n",
        );
        for (status, output, workers, kept) in [
            (tlc::HOLDS, "", 1, true),
            (tlc::HOLDS, "", 4, true),
            (tlc::SAFETY, "", 1, true),
            (tlc::SAFETY, "", 4, false),
            (tlc::LIVENESS, "", 1, true),
            (tlc::LIVENESS, "", 4, false),
            (tlc::SANY_REFUSED, "", 1, false),
            (tlc::ENDED_BY_SIGNAL, "", 1, false),
            (255, "", 1, false),
            (255, incomplete.as_str(), 1, true),
            (255, incomplete.as_str(), 4, false),
        ] {
            let answer = tlc::Answer {
                run: 1,
                status,
                output: output.to_string(),
                graph: None,
            };
            assert_eq!(
                answered(&answer, workers),
                kept,
                "{status} of {workers} worker(s): {output}"
            );
        }
    }

    /// Turns red if a run whose depth is read, which one worker searches, is
    /// answered by what more found, whose depth is only a bound; if one given
    /// more is not answered by what one found; or if a record that was cut or
    /// altered is read.
    #[test]
    fn what_one_worker_answered_is_read_for_more_and_never_the_converse() {
        let dir = WorkDir::new("test-kept-runs").expect("a working directory");
        let store = dir.path().join("store");
        std::fs::create_dir(&store).expect("a store");
        let key = "a".repeat(64);
        let path = store.join(format!("{key}.json"));
        let record = |workers: usize| Record {
            format: FORMAT,
            key: key.clone(),
            name: "M/M.cfg: a run".to_string(),
            unit: "M/M.cfg".to_string(),
            status: tlc::HOLDS,
            seconds: 1,
            workers,
            answer: String::new(),
            output: "said".to_string(),
            output_sha256: sha256_hex(b"said"),
            made: made_at("7"),
        };
        let plan = KeptRuns::at(dir.path(), None).expect("the runs kept");
        let reads = |text: String, workers: usize| {
            std::fs::write(&path, text).expect("written");
            let asked = plan
                .asked(key.clone(), "a run", workers)
                .expect("the run is named");
            plan.read(&asked).expect("read").is_some()
        };
        let text = |workers: usize| serde_json::to_string(&record(workers)).expect("a record");
        assert!(reads(text(1), 1));
        assert!(reads(text(1), 4));
        assert!(reads(text(4), 4));
        assert!(!reads(text(4), 1));
        assert!(!reads(text(1).replace("\"said\"", "\"sad\""), 1), "altered");
        assert!(!reads(text(1)[..40].to_string(), 1), "cut");
    }

    /// Turns red if the run of the lane a record names is read of a text that
    /// lacks a part of it.
    #[test]
    fn a_run_of_the_lane_is_named_whole() {
        assert_eq!(
            made_at_spec("9,abc,2026-12-27"),
            Ok(MadeAt {
                run: "9".to_string(),
                commit: "abc".to_string(),
                day: "2026-12-27".to_string(),
            })
        );
        for text in ["", "9,abc", "9,,2026-12-27", "9,abc,2026-12-27,more"] {
            assert!(made_at_spec(text).is_err(), "{text}");
        }
    }
}
