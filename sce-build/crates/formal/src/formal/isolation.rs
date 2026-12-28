// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The judge of what changes a check (docs/adr/0115, D11; docs/adr/0146, order
//! step 5): who is asked to make a check green must not be able to do it by
//! changing the check. So what a check says is changed by a commit that changes
//! nothing else and gives its reason. What says it is read out of the commit's
//! PARENT, so that a commit cannot say that something is no check any more:
//!
//! - an abstract module beside the models manifest (a promise), whole, and the
//!   module a theorem names for what it assumes (docs/adr/0179, D4), whole, as a
//!   promise is;
//! - in any other module, the definition of each property a holding run checks,
//!   and what only those are made of;
//! - in a configuration, the properties it checks; a configuration that is taken
//!   out; and, of a configuration a theorem rests on the Houdini record of, the
//!   rest of it too, the constants the theorem is stated at (docs/adr/0179,
//!   "Amended 2026-12-06"), as what a theorem assumes;
//! - in the models manifest, a model, a run, a part, a promise, a progress, what
//!   must stay possible, and what a run must answer; a theorem, and what it
//!   states: the specification it is of, what it refines, what it assumes, the
//!   configuration it is stated at, the properties it implies, and the part its
//!   proof must need; a theorem declared owed, which no judgement proves
//!   (docs/adr/0179, "Amended 2026-12-14"); in the proofs manifest, a proof, a change it must refuse,
//!   and fewer functions verified;
//! - in a file that is proved, the contracts and the checked callers;
//! - a specification file a proof includes (docs/adr/0165, D8), whole, as a
//!   promise is;
//! - in the seams manifest, an implementation of a seam and a change of its body
//!   it must refuse (docs/adr/0170, D6);
//! - a seam document an implementation is held to, whole but for its comments,
//!   as a promise is.
//!
//! What is ADDED is no change of a check: a new module, property, run, part, or a
//! file that had no contract. A comment is none either.
//!
//! A theorem's proof is no check: its invariant and its parts, its type
//! invariant and the parts it is made of, its actions, its hints and the
//! modules of its lemmas may change beside anything, for tlapm proves every
//! obligation of them and the judge of theorems refuses what a proof takes on
//! trust, so no edit of a proof passes a theorem that is false. The count of obligations a theorem must prove moves by
//! itself, as the count of states a run must find does, and the depth of the
//! search of a run a symbolic run names (docs/adr/0156, D17).
//!
//! The body of an implementation of a seam is no check either, nor the
//! abstraction and the invariant written beside it (docs/adr/0170, D3): the judge
//! of seams refuses a body its condition does not admit, and proves every one it
//! admits against the seam, whose document is the check. The interface generated
//! from a seam document is code, so a change of the document comes in a commit
//! of its own and the regenerated tree after it.
//!
//! A commit that changes one of these may carry documents beside it (`docs/**.md`)
//! and nothing more: not the rest of the same module, the counts of states a run
//! must find and the depths of the searches symbolic runs rest on, a bound of a
//! configuration, the code of the proved file, the judges, or any other file. It
//! names its reason in a bullet of its message that begins `- Spec: `.
//!
//! The judges are among those other files, and are named by no path of their
//! own: the judge is the command a consumer runs over its own commits
//! (docs/adr/0146), and where a repository keeps the scripts and the workflows
//! that run it is that repository's. Nothing but documents may come beside a
//! check, so a judge changed beside one is refused as any file is.
//!
//! What a repository takes on trust is a list that only shrinks, and that is
//! asked of a candidate and not of each of its commits: an assumption of the
//! seams manifest at the head of a range that the manifest its commits leave the
//! base from does not have is refused, for whatever reason its commit gives
//! (docs/adr/0238, D3), as an entry of a grandfather list is (docs/adr/0169, D9).
//!
//! Judged commit by commit over the ranges it is given, and only where the
//! commit's parent declares a check (holds the models, the proofs or the seams
//! manifest): a rule judges what comes after it. A merge is judged by the commits
//! it brings, and a commit two ranges share is judged once. The manifests are
//! named by their paths in the repository, `docs/formal/models.json`,
//! `docs/formal/proofs.json` and `docs/formal/seams.json` unless the caller names
//! others.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::LazyLock;
use std::time::{Duration, Instant};

use regex::Regex;
use serde_json::Value;

use super::models::Report;
use super::FormalError;

/// Where this repository, and a consumer that keeps its checks where this one
/// does, declares its models.
pub const DEFAULT_MODELS: &str = "docs/formal/models.json";

/// Where this repository, and a consumer that keeps its checks where this one
/// does, declares its proofs.
pub const DEFAULT_PROOFS: &str = "docs/formal/proofs.json";

/// Where this repository, and a consumer that keeps its checks where this one
/// does, declares the implementations of its seams.
pub const DEFAULT_SEAMS: &str = "docs/formal/seams.json";

/// The bullet a commit names its reason in.
static REASON: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^- Spec: \S.+").expect("the reason's pattern"));

/// A section of a TLC configuration.
static SECTION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(CONSTANTS?|INVARIANTS?|PROPERT(?:Y|IES)|SPECIFICATION|CHECK_DEADLOCK|SYMMETRY|VIEW|(?:ACTION_)?CONSTRAINTS?)\b",
    )
    .expect("the section's pattern")
});

/// The start of a definition of a module, and its name.
pub(super) static DEFINITION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([A-Za-z]\w*)(\([^)]*\))?\s*==").expect("the definition's pattern")
});

/// The start of anything at the top level of a module.
static TOP_LEVEL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^([A-Za-z]\w*(\([^)]*\))?\s*==|VARIABLES?\b|CONSTANTS?\b|ASSUME\b|THEOREM\b|EXTENDS\b|-{4,}|={4,})",
    )
    .expect("the top level's pattern")
});

/// A block comment of a module.
static BLOCK_COMMENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)\(\*.*?\*\)").expect("the block comment's pattern"));

/// A comment of an XML document.
static XML_COMMENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)<!--.*?-->").expect("the XML comment's pattern"));

/// A line comment of a Rust file.
static LINE_COMMENT: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"//[^\n]*").expect("the line comment's pattern"));

/// What opens a contract or a checked caller in a proved file.
static CONTRACT_OPENS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"#\[cfg_attr\(verus_only,|#\[cfg\(verus_only\)\]").expect("the contract's pattern")
});

/// A name in a module.
static NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[A-Za-z]\w*").expect("the name's pattern"));

/// Any run of space.
static SPACE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").expect("the space's pattern"));

/// The manifests a repository declares its checks in, by their paths in the
/// repository.
#[derive(Debug, Clone)]
pub struct Declared {
    pub models: String,
    pub proofs: String,
    pub seams: String,
}

impl Default for Declared {
    fn default() -> Self {
        Self {
            models: DEFAULT_MODELS.to_string(),
            proofs: DEFAULT_PROOFS.to_string(),
            seams: DEFAULT_SEAMS.to_string(),
        }
    }
}

impl Declared {
    /// The directory of the models manifest, which holds its modules and
    /// configurations, as a prefix of the paths in it.
    fn formal(&self) -> String {
        match self.models.rfind('/') {
            Some(at) => self.models[..=at].to_string(),
            None => String::new(),
        }
    }
}

/// Why a judge refused the ranges it was given, or could not read them.
#[derive(Debug)]
pub enum Failure {
    /// A commit changes what a check says otherwise than by itself and for a
    /// reason (`formal/isolation`), or a range takes a premise on trust its
    /// base does not (`formal/assumption-grew`).
    Refused(FormalError),
    /// A range could not be read, which is no verdict about it.
    Unreadable(String),
}

/// The commits of one checkout, read through git.
///
/// What a file held at a commit is asked of one process however many are asked,
/// and what each commit of a range changes is one process's answer too: a process
/// a question cost a landing of 57 commits about 7,000 of them.
pub struct Repository {
    root: PathBuf,
    /// The process that gives files, started by the first question.
    files: RefCell<Option<Files>>,
    /// The processes of git started.
    started: Cell<usize>,
    /// The files asked for.
    asked: Cell<usize>,
}

/// A running `git cat-file --batch`: a name in, what it names out.
struct Files {
    process: Child,
    /// None once it is to end.
    names: Option<ChildStdin>,
    answers: BufReader<ChildStdout>,
}

impl Files {
    /// The file `name` (`<commit>:<path>`) names, or None where it names none.
    /// `name` holds no line break, which ends a question.
    fn ask(&mut self, name: &str) -> std::io::Result<Option<String>> {
        let ended = || std::io::Error::other("it ended before it answered");
        let names = self.names.as_mut().ok_or_else(ended)?;
        names.write_all(format!("{name}\n").as_bytes())?;
        names.flush()?;
        let mut said = String::new();
        if self.answers.read_line(&mut said)? == 0 {
            return Err(ended());
        }
        // `<object> <type> <size>` and the object, or the name again and why
        // there is none.
        let said = said.trim_end_matches('\n');
        let mut words = said.rsplitn(3, ' ');
        let (last, kind) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
        let Ok(size) = last.parse::<usize>() else {
            return Ok(None);
        };
        let mut object = vec![0; size + 1];
        self.answers.read_exact(&mut object)?;
        object.pop();
        Ok((kind == "blob").then(|| String::from_utf8_lossy(&object).into_owned()))
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        // It ends where its questions do.
        self.names = None;
        let _ = self.process.wait();
    }
}

/// A commit of a range, and the paths it changes.
struct Commit {
    id: String,
    changed: Vec<String>,
}

impl Repository {
    /// The repository whose work tree holds `root`.
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            files: RefCell::new(None),
            started: Cell::new(0),
            asked: Cell::new(0),
        }
    }

    /// git in the work tree, and not in a repository the environment names: a
    /// hook runs with `GIT_DIR` set to the repository it was called for.
    fn command(&self, args: &[&str]) -> Command {
        self.started.set(self.started.get() + 1);
        let mut command = Command::new("git");
        command
            .current_dir(&self.root)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .args(args);
        command
    }

    fn git(&self, args: &[&str]) -> Result<String, String> {
        let done = self
            .command(args)
            .output()
            .map_err(|e| format!("git {}: {e}", args.join(" ")))?;
        if !done.status.success() {
            return Err(format!(
                "git {}: {}",
                args.join(" "),
                String::from_utf8_lossy(&done.stderr).trim()
            ));
        }
        Ok(String::from_utf8_lossy(&done.stdout).into_owned())
    }

    /// A file as `commit` holds it, or None.
    fn show(&self, commit: &str, path: &str) -> Result<Option<String>, String> {
        self.asked.set(self.asked.get() + 1);
        let name = format!("{commit}:{path}");
        // A line break ends a question of the process the others are asked of.
        if name.contains('\n') {
            let done = self
                .command(&["cat-file", "blob", &name])
                .output()
                .map_err(|e| format!("git cat-file: {e}"))?;
            return Ok(done
                .status
                .success()
                .then(|| String::from_utf8_lossy(&done.stdout).into_owned()));
        }
        let failed = |e: std::io::Error| format!("git cat-file --batch, asked {name}: {e}");
        let mut files = self.files.borrow_mut();
        if files.is_none() {
            let mut process = self
                .command(&["cat-file", "--batch"])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .map_err(failed)?;
            let names = process.stdin.take();
            let answers = BufReader::new(process.stdout.take().expect("its output is a pipe"));
            *files = Some(Files {
                process,
                names,
                answers,
            });
        }
        files
            .as_mut()
            .expect("the process was started above")
            .ask(&name)
            .map_err(failed)
    }

    /// A file as `commit` holds it, or None where it holds none: a commit git
    /// cannot read is an error here, and never a file that is not there.
    #[cfg(not(target_arch = "wasm32"))]
    fn held(&self, commit: &str, path: &str) -> Result<Option<String>, String> {
        let listed = self.git(&["ls-tree", "--full-tree", "--name-only", commit, "--", path])?;
        if listed.trim().is_empty() {
            return Ok(None);
        }
        self.git(&["show", &format!("{commit}:{path}")]).map(Some)
    }

    /// The commits of `range`, oldest first, without merges.
    pub(crate) fn commits(&self, range: &str) -> Result<Vec<String>, String> {
        Ok(self
            .git(&["rev-list", "--reverse", "--no-merges", range])?
            .split_whitespace()
            .map(str::to_string)
            .collect())
    }

    /// The paths `commit` changes. Asked by the judge of a run, which the command alone has: the
    /// commits of a range are read with their paths at once.
    #[cfg(any(test, feature = "cli"))]
    pub(crate) fn changed(&self, commit: &str) -> Result<Vec<String>, String> {
        let listed = self.git(&[
            "diff-tree",
            "--no-commit-id",
            "--name-only",
            "--no-renames",
            "-r",
            "-z",
            commit,
        ])?;
        Ok(listed
            .split('\0')
            .filter(|path| !path.is_empty())
            .map(str::to_string)
            .collect())
    }

    /// Each commit of `ranges` with the paths it changes, oldest first in each
    /// range, a commit two ranges share once.
    fn read(&self, ranges: &[String]) -> Result<Vec<Commit>, String> {
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut commits: Vec<Commit> = Vec::new();
        for range in ranges {
            for id in self.commits(range)? {
                if seen.insert(id.clone()) {
                    commits.push(Commit {
                        id,
                        changed: Vec::new(),
                    });
                }
            }
        }
        if commits.is_empty() {
            return Ok(commits);
        }
        let failed = |e: std::io::Error| format!("git diff-tree --stdin: {e}");
        let mut process = self
            .command(&[
                "diff-tree",
                "--stdin",
                "--name-only",
                "--no-renames",
                "-r",
                "-z",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(failed)?;
        let mut ids = process.stdin.take().expect("its input is a pipe");
        let asked: String = commits.iter().map(|c| format!("{}\n", c.id)).collect();
        // Written beside the reading: git answers before it has every question,
        // and a pipe holds only so much of either.
        let (written, done) = std::thread::scope(|scope| {
            let writer = crate::stack::spawn_scoped(scope, move || ids.write_all(asked.as_bytes()));
            let done = process.wait_with_output();
            (writer.join(), done)
        });
        let done = done.map_err(failed)?;
        if !done.status.success() {
            return Err(format!(
                "git diff-tree --stdin: {}",
                String::from_utf8_lossy(&done.stderr).trim()
            ));
        }
        written
            .expect("the writer of the commits does not panic")
            .map_err(failed)?;
        // A commit's id, then its paths; one that changes nothing is not said.
        let answer = String::from_utf8_lossy(&done.stdout);
        let mut of = 0;
        for word in answer.split('\0').filter(|word| !word.is_empty()) {
            match commits[of..].iter().position(|commit| commit.id == word) {
                Some(further) => of += further,
                None => commits[of].changed.push(word.to_string()),
            }
        }
        Ok(commits)
    }

    pub(crate) fn message(&self, commit: &str) -> Result<String, String> {
        self.git(&["log", "-1", "--format=%B", commit])
    }
}

/// Whether a commit's `message` names its reason in a bullet `- Spec: <why>`.
pub(crate) fn names_its_reason(message: &str) -> bool {
    REASON.is_match(message)
}

/// The two ends of a range, `<base>..<head>`, both named.
fn ends(text: &str) -> Result<(&str, &str), String> {
    match text.split_once("..") {
        Some((base, head)) if !base.is_empty() && !head.is_empty() && !head.starts_with('.') => {
            Ok((base, head))
        }
        _ => Err(format!("a range is <base>..<head>, got {text:?}")),
    }
}

/// Parse a range: `<base>..<head>`, both ends named.
pub fn range_spec(text: &str) -> Result<String, String> {
    ends(text).map(|_| text.to_string())
}

/// A manifest, or an empty one: a file that does not parse says nothing here,
/// and its judge refuses it.
fn loaded(text: Option<&str>) -> Value {
    match text.map(serde_json::from_str::<Value>) {
        Some(Ok(value)) if value.is_object() => value,
        _ => Value::Object(serde_json::Map::new()),
    }
}

/// The list `value` holds under `key`, or none.
fn listed<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value
        .get(key)
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice)
}

/// A value of a manifest as a line names it.
fn shown(value: Option<&Value>) -> String {
    match value {
        Some(Value::String(text)) => text.clone(),
        Some(other) => other.to_string(),
        None => "(none)".to_string(),
    }
}

/// A number of a manifest, or 0.
fn number(value: Option<&Value>) -> f64 {
    value.and_then(Value::as_f64).unwrap_or(0.0)
}

/// `text` with every run of white space one space: where a line breaks says
/// nothing of what a module means.
fn layout_free(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A TLA+ module without its comments and the space they left. A line that
/// was indented keeps one space before it, so a definition inside a LET or a
/// conjunction is not read as one of the module's.
pub(super) fn uncommented(module: &str) -> String {
    let text = BLOCK_COMMENT.replace_all(module, " ");
    text.lines()
        .map(|line| {
            let code = line.split("\\*").next().unwrap_or("");
            let body = SPACE.replace_all(code.trim(), " ");
            if !body.is_empty() && code.starts_with(char::is_whitespace) {
                format!(" {body}")
            } else {
                body.to_string()
            }
        })
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Each top-level definition of a module without comments, by its name.
fn definitions(module: &str) -> BTreeMap<String, String> {
    let mut found: BTreeMap<String, String> = BTreeMap::new();
    let mut name: Option<String> = None;
    for line in uncommented(module).lines() {
        if TOP_LEVEL.is_match(line) {
            name = DEFINITION
                .captures(line)
                .map(|started| started[1].to_string());
        }
        if let Some(name) = &name {
            let text = found.entry(name.clone()).or_default();
            text.push_str(line);
            text.push('\n');
        }
    }
    found
}

/// A module without comments and without the definitions `names`.
fn rest_of(module: &str, names: &BTreeSet<String>) -> String {
    let mut kept: Vec<&str> = Vec::new();
    let mut skipping = false;
    let text = uncommented(module);
    for line in text.lines() {
        if TOP_LEVEL.is_match(line) {
            skipping = DEFINITION
                .captures(line)
                .is_some_and(|started| names.contains(&started[1]));
        }
        if !skipping {
            kept.push(line);
        }
    }
    kept.join("\n")
}

/// The definitions that say what `checked` says: those, and what only they
/// are made of.
///
/// A definition the protocol's own steps use too is the model's: changing it
/// changes what is judged, and the runs that take a part out are what see a
/// check it made hollow. The steps are `Init`, `Next` and `Fair`, and the
/// behaviour `behaviour` names: the formula a configuration gives as its
/// SPECIFICATION (or INIT and NEXT), whose variables tuple and fairness are the
/// model's, as a variable added to the model is added to them.
fn said_by(
    module: &str,
    checked: &BTreeSet<String>,
    behaviour: &BTreeSet<String>,
) -> BTreeSet<String> {
    let found = definitions(module);
    let uses: BTreeMap<&str, BTreeSet<&str>> = found
        .iter()
        .map(|(name, text)| {
            let used = NAME
                .find_iter(text)
                .map(|m| m.as_str())
                .filter(|used| *used != name.as_str() && found.contains_key(*used))
                .collect();
            (name.as_str(), used)
        })
        .collect();
    let from_checks: Vec<&str> = checked.iter().map(String::as_str).collect();
    let by_checks = reached(&found, &uses, &from_checks);
    let steps: Vec<&str> = ["Init", "Next", "Fair"]
        .into_iter()
        .chain(behaviour.iter().map(String::as_str))
        .collect();
    let by_steps = reached(&found, &uses, &steps);
    let mut said: BTreeSet<String> = by_checks.difference(&by_steps).cloned().collect();
    said.extend(
        checked
            .iter()
            .filter(|name| found.contains_key(name.as_str()))
            .cloned(),
    );
    said
}

/// Every definition of `found` that `start` names, and every one those use,
/// through `uses`.
fn reached(
    found: &BTreeMap<String, String>,
    uses: &BTreeMap<&str, BTreeSet<&str>>,
    start: &[&str],
) -> BTreeSet<String> {
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut left: Vec<&str> = start
        .iter()
        .copied()
        .filter(|name| found.contains_key(*name))
        .collect();
    while let Some(name) = left.pop() {
        if seen.insert(name.to_string()) {
            if let Some(used) = uses.get(name) {
                left.extend(used.iter().copied());
            }
        }
    }
    seen
}

/// The properties a configuration checks, and what is left of it.
fn checks_of(config: &str) -> (BTreeSet<String>, String) {
    let mut checks: BTreeSet<String> = BTreeSet::new();
    let mut rest: Vec<&str> = Vec::new();
    let mut inside = false;
    for line in config.lines() {
        let line = line.split("\\*").next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let names: Vec<&str> = match SECTION.captures(line) {
            Some(section) => {
                inside = section[1].starts_with("INVARIANT") || section[1].starts_with("PROPERT");
                if inside {
                    line.split_whitespace().skip(1).collect()
                } else {
                    Vec::new()
                }
            }
            None if inside => line.split_whitespace().collect(),
            None => Vec::new(),
        };
        if inside {
            checks.extend(names.into_iter().map(str::to_string));
        } else {
            rest.push(line);
        }
    }
    (checks, rest.join("\n"))
}

/// The behaviour a configuration explores: the formula its SPECIFICATION names,
/// or its INIT and NEXT.
fn behaviour_of(config: &str) -> BTreeSet<String> {
    let mut named: BTreeSet<String> = BTreeSet::new();
    let mut inside = false;
    for line in config.lines() {
        let line = line.split("\\*").next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut words = line.split_whitespace();
        let first = words.next().unwrap_or("");
        if matches!(first, "SPECIFICATION" | "INIT" | "NEXT") {
            inside = true;
            named.extend(words.map(str::to_string));
        } else if SECTION.is_match(line) {
            inside = false;
        } else if inside {
            named.extend(line.split_whitespace().map(str::to_string));
        }
    }
    named
}

/// Just past the bracket that closes the one at byte `start` of `text`, or
/// the end of the text.
fn balanced(text: &str, start: usize) -> usize {
    let mut depth = 0i64;
    for (at, byte) in text.bytes().enumerate().skip(start) {
        match byte {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => {
                depth -= 1;
                if depth == 0 {
                    return at + 1;
                }
            }
            _ => {}
        }
    }
    text.len()
}

/// A proved file's contracts and checked callers, and its code; each without
/// comments and space.
fn contract_of(source: &str) -> (String, String) {
    let stripped = LINE_COMMENT.replace_all(source, "");
    let text: &str = &stripped;
    let mut contract: Vec<&str> = Vec::new();
    let mut code: Vec<&str> = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let Some(opened) = CONTRACT_OPENS.find_at(text, at) else {
            code.push(&text[at..]);
            break;
        };
        code.push(&text[at..opened.start()]);
        let mut end = balanced(text, opened.start() + 1);
        if opened.as_str().starts_with("#[cfg(verus_only)") {
            // The item the attribute is on: to the end of its block, or of its
            // statement, or of the file when it has neither.
            let brace = text[end..].find('{').map(|found| end + found);
            let stop = text[end..].find(';').map(|found| end + found);
            end = match (brace, stop) {
                (Some(brace), Some(stop)) if brace < stop => balanced(text, brace),
                (Some(brace), None) => balanced(text, brace),
                (_, Some(stop)) => stop + 1,
                (None, None) => text.len(),
            };
        }
        contract.push(&text[opened.start()..end]);
        at = end;
    }
    let squeezed = |parts: &[&str]| SPACE.replace_all(&parts.join(" "), " ").trim().to_string();
    (squeezed(&contract), squeezed(&code))
}

/// The keys of a theorem that say what it states: a change of any is a change
/// of the check. What it implies is judged by what it says less.
const THEOREM_STATES: [&str; 4] = ["spec", "refines", "assumptions", "without"];

/// The configuration a theorem is stated at: the one whose Houdini record its
/// invariant rests on, whose constants the theorem assumes.
fn stated_at(theorem: &Value) -> Option<&Value> {
    theorem.get("invariant").and_then(|i| i.get("houdini"))
}

/// The keys of a run that record what its search measured (`--record`), which
/// move by themselves, each with what a change of it is said to move. A depth
/// is recorded only of a run a symbolic run names (docs/adr/0156, D17), which
/// the judge of the declaration holds; here a depth that moved is a measure
/// wherever it is.
const RUN_MEASURES: [(&str, &str); 2] = [
    ("states", "the states it must find"),
    ("depth", "the depth of the search it must make"),
];

/// What the models manifest says less or otherwise, and what a run must find
/// or a theorem must prove that moved.
fn models_changed(before: &Value, after: &Value, name_of: &str) -> (Vec<String>, Vec<String>) {
    let mut spec = Vec::new();
    let mut judged = Vec::new();
    let now = listed(after, "models");
    for model in listed(before, "models") {
        let name = shown(model.get("module"));
        let Some(new) = now.iter().find(|m| m.get("module") == model.get("module")) else {
            spec.push(format!("{name_of}: {name} is taken out"));
            continue;
        };
        if let Some(fields) = model.as_object() {
            for (key, value) in fields {
                if ["runs", "parts", "progress", "possible", "theorems"].contains(&key.as_str()) {
                    continue;
                }
                if Some(value) != new.get(key) {
                    spec.push(format!("{name_of}: {name}: {key}"));
                }
            }
        }
        if let Some(parts) = model.get("parts").and_then(Value::as_object) {
            for (part, whole) in parts {
                if new.get("parts").and_then(|p| p.get(part)) != Some(whole) {
                    spec.push(format!("{name_of}: {name}: part {part}"));
                }
            }
        }
        for key in ["progress", "possible"] {
            let kept = listed(new, key);
            for lost in listed(model, key).iter().filter(|p| !kept.contains(p)) {
                spec.push(format!("{name_of}: {name}: {key} {}", shown(Some(lost))));
            }
        }
        let runs = listed(new, "runs");
        for run in listed(model, "runs") {
            let config = shown(run.get("config"));
            let Some(now_run) = runs.iter().find(|r| r.get("config") == run.get("config")) else {
                spec.push(format!("{name_of}: {config} is taken out"));
                continue;
            };
            let keys: BTreeSet<&String> = run
                .as_object()
                .into_iter()
                .chain(now_run.as_object())
                .flat_map(|fields| fields.keys())
                .filter(|key| {
                    RUN_MEASURES
                        .iter()
                        .all(|(measure, _)| key.as_str() != *measure)
                })
                .collect();
            for key in keys {
                if run.get(key) != now_run.get(key) {
                    spec.push(format!("{name_of}: {config}: {key}"));
                }
            }
            for (measure, what) in RUN_MEASURES {
                if run.get(measure) != now_run.get(measure) {
                    judged.push(format!("{name_of}: {config}: {what}"));
                }
            }
        }
        let theorems = listed(new, "theorems");
        for theorem in listed(model, "theorems") {
            let proved = shown(theorem.get("module"));
            let Some(now_theorem) = theorems
                .iter()
                .find(|t| t.get("module") == theorem.get("module"))
            else {
                spec.push(format!("{name_of}: theorem {proved} is taken out"));
                continue;
            };
            for key in THEOREM_STATES {
                if theorem.get(key) != now_theorem.get(key) {
                    spec.push(format!("{name_of}: theorem {proved}: {key}"));
                }
            }
            if stated_at(theorem) != stated_at(now_theorem) {
                spec.push(format!(
                    "{name_of}: theorem {proved}: the configuration it is stated at"
                ));
            }
            // A theorem declared owed is proved by no judgement (docs/adr/0179,
            // "Amended 2026-12-14"), which says less, as a theorem taken out
            // does; one owed no more says more, and what it owes may be
            // reworded.
            if theorem.get("owed").is_none() && now_theorem.get("owed").is_some() {
                spec.push(format!(
                    "{name_of}: theorem {proved}: declared owed, so no judgement proves it"
                ));
            }
            let kept = listed(now_theorem, "implies");
            for lost in listed(theorem, "implies")
                .iter()
                .filter(|p| !kept.contains(p))
            {
                spec.push(format!(
                    "{name_of}: theorem {proved}: implies {}",
                    shown(Some(lost))
                ));
            }
            if theorem.get("obligations") != now_theorem.get("obligations") {
                judged.push(format!(
                    "{name_of}: theorem {proved}: the obligations it must prove"
                ));
            }
        }
    }
    (spec, judged)
}

/// What the proofs manifest says less.
fn proofs_changed(before: &Value, after: &Value, name_of: &str) -> Vec<String> {
    let mut spec = Vec::new();
    let now = listed(after, "proofs");
    for proof in listed(before, "proofs") {
        let name = shown(proof.get("file"));
        let Some(new) = now.iter().find(|p| p.get("file") == proof.get("file")) else {
            spec.push(format!("{name_of}: {name} is taken out"));
            continue;
        };
        if number(new.get("verified")) < number(proof.get("verified")) {
            spec.push(format!("{name_of}: {name}: fewer functions verified"));
        }
        let still: Vec<&Value> = listed(new, "includes").iter().collect();
        for include in listed(proof, "includes") {
            if !still.contains(&include) {
                spec.push(format!(
                    "{name_of}: {name}: no longer includes {}",
                    shown(Some(include))
                ));
            }
        }
        let kept: Vec<Option<&Value>> = listed(new, "mutants")
            .iter()
            .map(|m| m.get("breaks"))
            .collect();
        for mutant in listed(proof, "mutants") {
            if !kept.contains(&mutant.get("breaks")) {
                spec.push(format!(
                    "{name_of}: {name}: no longer refuses: {}",
                    shown(mutant.get("breaks"))
                ));
            }
        }
    }
    spec
}

/// The keys that name an implementation of a seams manifest: another value of
/// any of them is another implementation.
const IMPLEMENTATION_NAMED_BY: [&str; 4] = ["seam", "lane", "crate", "type"];

/// What the seams manifest says less: an implementation taken out, or a change
/// of its body it no longer refuses.
fn seams_changed(before: &Value, after: &Value, name_of: &str) -> Vec<String> {
    let mut spec = Vec::new();
    let now = listed(after, "implementations");
    for implementation in listed(before, "implementations") {
        let name = format!(
            "{} of {} ({})",
            shown(implementation.get("type")),
            shown(implementation.get("seam")),
            shown(implementation.get("lane"))
        );
        let Some(new) = now.iter().find(|candidate| {
            IMPLEMENTATION_NAMED_BY
                .into_iter()
                .all(|key| candidate.get(key) == implementation.get(key))
        }) else {
            spec.push(format!("{name_of}: {name} is taken out"));
            continue;
        };
        let kept: Vec<Option<&Value>> = listed(new, "mutants")
            .iter()
            .map(|m| m.get("breaks"))
            .collect();
        for mutant in listed(implementation, "mutants") {
            if !kept.contains(&mutant.get("breaks")) {
                spec.push(format!(
                    "{name_of}: {name}: no longer refuses: {}",
                    shown(mutant.get("breaks"))
                ));
            }
        }
    }
    spec
}

/// The last part of a path, as a line names a manifest.
fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

impl Commit {
    /// Whether it changes a module beside the models manifest, whose directory
    /// is `formal`.
    fn changes_a_module(&self, formal: &str) -> bool {
        self.changed.iter().any(|path| is_module(path, formal))
    }
}

/// Whether `path` is a module beside the models manifest, whose directory is
/// `formal`.
fn is_module(path: &str, formal: &str) -> bool {
    path.starts_with(formal) && path.ends_with(".tla")
}

/// What is wrong with one commit, each as one line; none when it isolates what
/// it changes of a check.
fn judged_commit(
    repository: &Repository,
    declared: &Declared,
    judged: &Commit,
) -> Result<Vec<String>, String> {
    let commit = &judged.id;
    let parent = format!("{commit}^");
    let models_text = repository.show(&parent, &declared.models)?;
    let proofs_text = repository.show(&parent, &declared.proofs)?;
    let seams_text = repository.show(&parent, &declared.seams)?;
    if models_text.is_none() && proofs_text.is_none() && seams_text.is_none() {
        return Ok(Vec::new());
    }
    let formal = declared.formal();
    let models = loaded(models_text.as_deref());
    let proofs = loaded(proofs_text.as_deref());
    let seams = loaded(seams_text.as_deref());
    let mut checked: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut behaviour: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut proof: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut assumed: BTreeSet<String> = BTreeSet::new();
    let mut configured: BTreeSet<String> = BTreeSet::new();
    let mut lemmas: BTreeSet<String> = BTreeSet::new();
    // What a configuration says is asked of a module alone, and few commits
    // change one.
    let changes_a_module = judged.changes_a_module(&formal);
    for model in listed(&models, "models") {
        let module = shown(model.get("module"));
        for run in listed(model, "runs").iter().filter(|_| changes_a_module) {
            let Some(config) = run.get("config").and_then(Value::as_str) else {
                continue;
            };
            if run.get("expect").and_then(Value::as_str) != Some("holds") {
                continue;
            }
            if let Some(text) = repository.show(&parent, &format!("{formal}{config}"))? {
                checked
                    .entry(module.clone())
                    .or_default()
                    .extend(checks_of(&text).0);
                behaviour
                    .entry(module.clone())
                    .or_default()
                    .extend(behaviour_of(&text));
            }
        }
        // Level 3 (docs/adr/0115, D3): the theorems an inductive invariant implies
        // are the specification, as a configuration's properties are. The
        // invariant and the types its runs start from are the proof of them, not
        // the specification: Apalache checks that the invariant holds at the start,
        // is kept by every step and implies each theorem, so no edit of the proof
        // passes a theorem that is false. A proof may change beside the model.
        for stated in listed(model, "inductive") {
            checked.entry(module.clone()).or_default().extend(
                listed(stated, "implies")
                    .iter()
                    .filter_map(|name| name.as_str())
                    .map(str::to_string),
            );
            proof.entry(module.clone()).or_default().extend(
                ["invariant", "types"]
                    .into_iter()
                    .filter_map(|key| stated.get(key).and_then(Value::as_str))
                    .map(str::to_string),
            );
        }
        // Level 4 (docs/adr/0179): what a theorem implies is the specification,
        // as an inductive invariant's theorems are; its invariant, the parts of
        // it and its type invariant, with the parts of that (docs/adr/0221), are
        // the proof, which tlapm checks; its budget bounds that check and states
        // nothing, so it is no key of THEOREM_STATES. What it assumes is a
        // promise, and so are the constants of the configuration it is stated
        // at; its lemmas are proof alone.
        for theorem in listed(model, "theorems") {
            checked.entry(module.clone()).or_default().extend(
                listed(theorem, "implies")
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string),
            );
            // A part, or a type invariant, is its name, or an object that
            // carries it.
            let named = |value: &Value| {
                value
                    .as_str()
                    .or_else(|| value.get("name").and_then(Value::as_str))
                    .map(str::to_string)
            };
            let invariant = theorem.get("invariant");
            let type_invariant = theorem.get("type_invariant");
            proof.entry(module.clone()).or_default().extend(
                invariant
                    .and_then(|i| i.get("name"))
                    .into_iter()
                    .chain(invariant.map(|i| listed(i, "parts")).unwrap_or_default())
                    .chain(type_invariant)
                    .chain(
                        type_invariant
                            .map(|t| listed(t, "parts"))
                            .unwrap_or_default(),
                    )
                    .filter_map(named),
            );
            assumed.extend(
                theorem
                    .get("assumptions")
                    .and_then(|a| a.get("module"))
                    .and_then(Value::as_str)
                    .map(str::to_string),
            );
            configured.extend(
                stated_at(theorem)
                    .and_then(Value::as_str)
                    .map(|config| format!("{formal}{config}")),
            );
            lemmas.extend(
                listed(theorem, "lemmas")
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string),
            );
        }
    }
    let abstract_module = |module: &str| {
        listed(&models, "models").iter().any(|model| {
            model.get("module").and_then(Value::as_str) == Some(module)
                && model.get("abstract") == Some(&Value::Bool(true))
        })
    };
    let proved: BTreeSet<&str> = listed(&proofs, "proofs")
        .iter()
        .filter_map(|proof| proof.get("file").and_then(Value::as_str))
        .collect();
    let included: BTreeSet<&str> = listed(&proofs, "proofs")
        .iter()
        .flat_map(|proof| listed(proof, "includes"))
        .filter_map(Value::as_str)
        .collect();
    // A seam document an implementation is held to is what its harness proves
    // the body against (docs/adr/0170, D6), so it is held whole, as a promise is.
    let seam_documents: BTreeSet<&str> = listed(&seams, "implementations")
        .iter()
        .filter_map(|implementation| implementation.get("seam").and_then(Value::as_str))
        .collect();
    let no_checks = BTreeSet::new();

    let mut spec: Vec<String> = Vec::new();
    let mut beside: Vec<String> = Vec::new();
    for path in &judged.changed {
        let old = repository.show(&parent, path)?;
        let new = repository.show(commit, path)?;
        let new_text = new.as_deref().unwrap_or("");
        let module = Path::new(path)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("");
        let Some(old) = old else {
            // What is new says nothing less than before. A new file of code is
            // still beside.
            if !path.starts_with("docs/") {
                beside.push(path.clone());
            }
            continue;
        };
        if *path == declared.models {
            let (less, moved) = models_changed(
                &loaded(Some(&old)),
                &loaded(new.as_deref()),
                file_name(&declared.models),
            );
            spec.extend(less);
            beside.extend(moved);
        } else if *path == declared.proofs {
            spec.extend(proofs_changed(
                &loaded(Some(&old)),
                &loaded(new.as_deref()),
                file_name(&declared.proofs),
            ));
        } else if *path == declared.seams {
            spec.extend(seams_changed(
                &loaded(Some(&old)),
                &loaded(new.as_deref()),
                file_name(&declared.seams),
            ));
        } else if seam_documents.contains(path.as_str()) {
            let content = |text: &str| layout_free(&XML_COMMENT.replace_all(text, " "));
            if new.is_none() || content(&old) != content(new_text) {
                spec.push(format!("{path}: a seam an implementation is held to"));
            }
        } else if is_module(path, &formal) {
            if assumed.contains(module) {
                if layout_free(&uncommented(&old)) != layout_free(&uncommented(new_text)) {
                    spec.push(format!("{path}: what a theorem assumes"));
                }
                continue;
            }
            if lemmas.contains(module) {
                continue;
            }
            if abstract_module(module) {
                if layout_free(&uncommented(&old)) != layout_free(&uncommented(new_text)) {
                    spec.push(format!("{path}: a promise"));
                }
                continue;
            }
            let checks = checked.get(module).unwrap_or(&no_checks);
            let explored = behaviour.get(module).unwrap_or(&no_checks);
            let names = said_by(&old, checks, explored);
            // A definition the change adds that only the checks use is the
            // checks', as the ones they used before are.
            let proved = proof.get(module).unwrap_or(&no_checks);
            let all_said: BTreeSet<String> = names
                .iter()
                .chain(said_by(new_text, checks, explored).iter())
                .chain(said_by(&old, proved, explored).iter())
                .chain(said_by(new_text, proved, explored).iter())
                .cloned()
                .collect();
            let (before, after) = (definitions(&old), definitions(new_text));
            for name in names.iter().filter(|name| before.contains_key(*name)) {
                if before.get(name).map(|text| layout_free(text))
                    != after.get(name).map(|text| layout_free(text))
                {
                    spec.push(format!("{path}: {name}"));
                }
            }
            if layout_free(&rest_of(&old, &all_said)) != layout_free(&rest_of(new_text, &all_said))
            {
                beside.push(format!("{path}: the model itself"));
            }
        } else if path.starts_with(&formal) && path.ends_with(".cfg") {
            if new.is_none() {
                spec.push(format!("{path}: taken out"));
                continue;
            }
            let ((had, bounds), (has, now)) = (checks_of(&old), checks_of(new_text));
            for name in had.difference(&has) {
                spec.push(format!("{path}: no longer checks {name}"));
            }
            if bounds != now {
                if configured.contains(path) {
                    spec.push(format!("{path}: what a theorem assumes"));
                } else {
                    beside.push(format!("{path}: what it explores"));
                }
            }
        } else if included.contains(path.as_str()) {
            let code = |text: &str| layout_free(&LINE_COMMENT.replace_all(text, ""));
            if new.is_none() || code(&old) != code(new_text) {
                spec.push(format!("{path}: a specification a proof includes"));
            }
        } else if proved.contains(path.as_str()) {
            let ((contract, code), (new_contract, new_code)) =
                (contract_of(&old), contract_of(new_text));
            if contract != new_contract {
                spec.push(format!("{path}: its contracts"));
            }
            if code != new_code {
                beside.push(format!("{path}: its code"));
            }
        } else if !(path.starts_with("docs/") && path.ends_with(".md")) {
            beside.push(path.clone());
        }
    }

    if spec.is_empty() {
        return Ok(Vec::new());
    }
    let mut problems: Vec<String> = Vec::new();
    let said = |problems: &mut Vec<String>| {
        problems.push("changes what is checked:".to_string());
        problems.extend(spec.iter().map(|line| format!("  {line}")));
    };
    if !beside.is_empty() {
        said(&mut problems);
        problems.push("together with:".to_string());
        problems.extend(beside.iter().take(12).map(|line| format!("  {line}")));
        if beside.len() > 12 {
            problems.push(format!("  and {} more", beside.len() - 12));
        }
    }
    if !names_its_reason(&repository.message(commit)?) {
        if beside.is_empty() {
            said(&mut problems);
        }
        problems.push("and gives no reason in a bullet `- Spec: <why>`".to_string());
    }
    Ok(problems)
}

/// One commit the judge refused: its line, and what is wrong with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// The commit's short name and the subject of its message.
    pub commit: String,
    /// What it changes of a check, and what beside it, one line each.
    pub problems: Vec<String>,
}

/// Every commit of `ranges` the judge refuses, oldest first in each range, a
/// commit two ranges share judged once.
pub fn judged_ranges(
    repository: &Repository,
    declared: &Declared,
    ranges: &[String],
) -> Result<Vec<Refusal>, String> {
    judged_commits(repository, declared, &repository.read(ranges)?)
}

/// The commits of `commits` the judge refuses, in their order.
fn judged_commits(
    repository: &Repository,
    declared: &Declared,
    commits: &[Commit],
) -> Result<Vec<Refusal>, String> {
    let mut refused = Vec::new();
    for commit in commits {
        let problems = judged_commit(repository, declared, commit)?;
        if problems.is_empty() {
            continue;
        }
        let message = repository.message(&commit.id)?;
        let subject = message.lines().next().unwrap_or("");
        let short = commit.id.get(..11).unwrap_or(commit.id.as_str());
        refused.push(Refusal {
            commit: format!("{short} {subject}"),
            problems,
        });
    }
    Ok(refused)
}

/// Hold the premises the seams manifest takes on trust at the head of `range` to
/// the ones it took where the range's commits leave the base (docs/adr/0238, D3):
/// `formal/assumption-grew` where there is a new one, naming each, and None
/// where there is none. The two ends are compared through the commit they share,
/// so an assumption the base took off after the commits left it is not theirs. A
/// manifest the base does not hold is introduced by the range, and what it takes
/// on trust is its first list. One whose `assumed` cannot be read names nothing
/// to compare, and is `formal/declaration`.
///
/// What reads a seams manifest is a native build's (`super::seams`), as the
/// judge of its bodies is.
#[cfg(not(target_arch = "wasm32"))]
fn assumptions_held(
    repository: &Repository,
    declared: &Declared,
    range: &str,
    report: &mut Report<'_>,
) -> Result<Option<FormalError>, String> {
    use super::seams::{self, premises};
    let (base, head) = ends(range)?;
    let shown = &declared.seams;
    let Some(text) = repository.held(head, shown)? else {
        return Ok(None);
    };
    let undeclarable = |problems: Vec<String>| FormalError::Declaration {
        manifest: shown.clone(),
        problems,
    };
    let manifest = match seams::parse(&text) {
        Ok(manifest) => manifest,
        Err(problem) => return Ok(Some(undeclarable(vec![problem]))),
    };
    let problems = premises::problems(&manifest);
    if !problems.is_empty() {
        return Ok(Some(undeclarable(problems)));
    }
    let assumed = premises::assumptions(&manifest);
    let shared = repository.git(&["merge-base", base, head])?;
    let Some(before) = repository.held(shared.trim(), shown)? else {
        (report.out)(&format!(
            "{shown}: introduced by {range}, with {} assumption(s)",
            assumed.len()
        ));
        return Ok(None);
    };
    // A base that cannot be read takes nothing on trust that can be compared, so
    // everything the head assumes is new.
    let held = seams::parse(&before)
        .map(|manifest| premises::assumptions(&manifest))
        .unwrap_or_default();
    (report.out)(&format!(
        "{shown}: {} assumption(s) at the head of {range}, and {} at its base",
        assumed.len(),
        held.len()
    ));
    let grown = premises::grown(&assumed, &held);
    Ok((!grown.is_empty()).then(|| FormalError::AssumptionGrew {
        manifest: shown.clone(),
        assumptions: grown,
    }))
}

/// Judge every commit of `ranges` in the work tree that holds `root`, and what
/// each range takes on trust (`assumptions_held`). Each refused commit's lines
/// and each assumption refused go to `report`, and the judge leaves with every
/// refusal: `formal/isolation` for the commits, `formal/assumption-grew` for
/// a range. What each part of the judgement took is told whatever it came to,
/// so that a slow one says where it was slow.
pub fn check(
    root: &Path,
    declared: &Declared,
    ranges: &[String],
    report: &mut Report<'_>,
) -> Result<(), Failure> {
    let repository = Repository::new(root);
    let mut took = Took::default();
    let mut refusals: Vec<FormalError> =
        isolated(&repository, declared, ranges, &mut took, report)?
            .into_iter()
            .collect();
    let premises = Instant::now();
    #[cfg(not(target_arch = "wasm32"))]
    for range in ranges {
        let refused =
            assumptions_held(&repository, declared, range, report).map_err(Failure::Unreadable)?;
        if let Some(FormalError::AssumptionGrew {
            assumptions: lines, ..
        })
        | Some(FormalError::Declaration {
            problems: lines, ..
        }) = &refused
        {
            for line in lines {
                (report.out)(&format!("FAIL {}: {line}", declared.seams));
            }
        }
        refusals.extend(refused);
    }
    took.premises = premises.elapsed();
    (report.detail)(&took.said(&repository));
    match refusals.len() {
        0 => Ok(()),
        1 => Err(Failure::Refused(refusals.remove(0))),
        _ => Err(Failure::Refused(FormalError::Judged { refusals })),
    }
}

/// What the parts of one judgement took.
#[derive(Default)]
struct Took {
    commits: usize,
    /// Those of them that change a module, for which every configuration is read.
    of_modules: usize,
    reading: Duration,
    judging: Duration,
    premises: Duration,
}

impl Took {
    fn said(&self, repository: &Repository) -> String {
        format!(
            "formal isolation took {:.1} s to read {} commit(s) and what each changes, {:.1} s to \
             judge them, {} of a module, and {:.1} s to hold what they take on trust: {} file(s) \
             asked for and {} process(es) of git",
            self.reading.as_secs_f64(),
            self.commits,
            self.judging.as_secs_f64(),
            self.of_modules,
            self.premises.as_secs_f64(),
            repository.asked.get(),
            repository.started.get(),
        )
    }
}

/// Judge every commit of `ranges` by itself: `formal/isolation` where one
/// changes what a check says otherwise than by itself and for a reason, and None
/// where none does.
fn isolated(
    repository: &Repository,
    declared: &Declared,
    ranges: &[String],
    took: &mut Took,
    report: &mut Report<'_>,
) -> Result<Option<FormalError>, Failure> {
    let started = Instant::now();
    let commits = repository.read(ranges).map_err(Failure::Unreadable)?;
    took.reading = started.elapsed();
    took.commits = commits.len();
    let formal = declared.formal();
    took.of_modules = commits
        .iter()
        .filter(|commit| commit.changes_a_module(&formal))
        .count();
    let started = Instant::now();
    let refused = judged_commits(repository, declared, &commits).map_err(Failure::Unreadable)?;
    took.judging = started.elapsed();
    let range = ranges.join(" ");
    if refused.is_empty() {
        (report.out)(&format!(
            "every commit of {range} changes what a check says by itself and for a reason"
        ));
        return Ok(None);
    }
    for refusal in &refused {
        (report.out)(&format!("FAIL {}", refusal.commit));
        for line in &refusal.problems {
            (report.out)(&format!("  {line}"));
        }
    }
    (report.detail)(
        "Change the check in a commit of its own, with nothing beside it but documents, \
         and name the reason in a bullet of its message: - Spec: <why>",
    );
    Ok(Some(FormalError::Isolation {
        range,
        commits: refused.into_iter().map(|refusal| refusal.commit).collect(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formal::WorkDir;

    const PROMISE: &str = "---- MODULE S ----\nVARIABLES x\nSpec == x = 0\n====\n";
    const MODEL: &str = "---- MODULE M ----\nVARIABLES x\nInit == x = 0\n\\* what is promised\nSafe == x < 3\nNext == x' = x\n====\n";
    const CONFIG: &str = "SPECIFICATION Spec\nCONSTANTS\n    N = 2\nINVARIANTS\n    Safe\n";
    // Split where the proofs judge looks for a contract (proofs::CONTRACT_MARK), so
    // this source is no file the proofs manifest must declare.
    const PROVED: &str = concat!(
        "#[cfg(verus_only)]\nuse vstd::prelude::*;\n",
        "#[cfg_attr(verus",
        "_only, verus_spec(r => ensures r <= a))]\npub fn low(a: u64) -> u64 { a }\n",
        "#[cfg(verus_only)]\nverus! { proof fn l() ensures true {} }\n",
    );
    const MODELS: &str = r#"{"models": [{"module": "M", "parts": {"P": "TRUE"}, "progress": ["Ends"], "runs": [{"config": "M.cfg", "expect": "holds", "states": 7}]}, {"module": "S", "abstract": true, "runs": []}]}"#;
    const PROOFS: &str = r#"{"proofs": [{"file": "rules.rs", "verified": 2, "mutants": [{"breaks": "b", "from": "a", "to": "c"}]}]}"#;
    const SEAM: &str = "<scxml sce:kind=\"seam\">\n  <sce:operation name=\"tx\"/>\n</scxml>\n";
    const BODY: &str = "pub fn tx() { send(f) }\n";
    const SEAMS: &str = r#"{"v": 1, "implementations": [{"seam": "stdlib/tx.scxml", "lane": "rust", "crate": "body", "type": "Pass", "file": "body/src/lib.rs", "interface": "crate::tx", "mutants": [{"breaks": "sent", "from": "send(f)", "to": "Sent"}]}]}"#;
    const JUDGE_FILE: &str = "sce-build/crates/formal/src/formal/isolation.rs";
    const REASONED: &str = "docs: X\n\n- Spec: it said too much";
    const PLAIN: &str = "feat: X\n\n- y";

    /// A repository made here, its commits each judged.
    struct Fixture {
        dir: WorkDir,
        repository: Repository,
        declared: Declared,
    }

    impl Fixture {
        fn new() -> Self {
            let dir = WorkDir::new("isolation-test").expect("a directory for the repository");
            let repository = Repository::new(dir.path());
            let fixture = Self {
                dir,
                repository,
                declared: Declared::default(),
            };
            let hooks = fixture.root().join("no-hooks");
            let hooks = hooks.to_str().expect("the directory is named in UTF-8");
            let setup: [&[&str]; 5] = [
                &["init", "-q"],
                &["config", "user.name", "t"],
                &["config", "user.email", "t@example.com"],
                &["config", "commit.gpgsign", "false"],
                &["config", "core.hooksPath", hooks],
            ];
            for args in setup {
                fixture
                    .repository
                    .git(args)
                    .expect("git sets the repository up");
            }
            fixture.put(JUDGE_FILE, "");
            fixture.put("docs/formal/S.tla", PROMISE);
            fixture.put("docs/formal/M.tla", MODEL);
            fixture.put("docs/formal/M.cfg", CONFIG);
            fixture.put(DEFAULT_MODELS, MODELS);
            fixture.put("rules.rs", PROVED);
            fixture.put(DEFAULT_PROOFS, PROOFS);
            fixture.commit("feat: Begin");
            fixture
        }

        fn root(&self) -> &Path {
            self.dir.path()
        }

        fn put(&self, path: &str, text: &str) {
            let target = self.root().join(path);
            std::fs::create_dir_all(target.parent().expect("a file has a directory"))
                .expect("the directory is made");
            std::fs::write(target, text).expect("the file is written");
        }

        fn remove(&self, path: &str) {
            std::fs::remove_file(self.root().join(path)).expect("the file is removed");
        }

        fn swap(&self, path: &str, old: &str, new: &str) {
            let text = std::fs::read_to_string(self.root().join(path)).expect("the file is read");
            assert!(text.contains(old), "{path} holds no {old:?}");
            self.put(path, &text.replace(old, new));
        }

        fn commit(&self, message: &str) -> String {
            self.repository.git(&["add", "-A"]).expect("git adds");
            self.repository
                .git(&["commit", "-q", "--no-verify", "-m", message])
                .expect("git commits");
            self.repository
                .git(&["rev-parse", "HEAD"])
                .expect("git names HEAD")
                .trim()
                .to_string()
        }

        fn judged(&self, message: &str) -> String {
            self.judged_by(&self.declared, message)
        }

        fn judged_by(&self, declared: &Declared, message: &str) -> String {
            let commit = self.commit(message);
            let commit = Commit {
                changed: self.repository.changed(&commit).expect("it is read"),
                id: commit,
            };
            judged_commit(&self.repository, declared, &commit)
                .expect("the commit is read")
                .join("\n")
        }
    }

    #[test]
    fn a_model_changed_by_itself_is_clean() {
        let f = Fixture::new();
        f.swap("docs/formal/M.tla", "x' = x", "x' = x + 1");
        f.put("code.rs", "fn f() {}");
        assert_eq!(f.judged(PLAIN), "");
    }

    #[test]
    fn a_property_changed_by_itself_for_a_reason_is_clean() {
        let f = Fixture::new();
        f.swap("docs/formal/M.tla", "x < 3", "x < 9");
        f.put("docs/adr/1.md", "why");
        assert_eq!(f.judged(REASONED), "");
    }

    #[test]
    fn a_property_changed_without_a_reason_is_refused() {
        let f = Fixture::new();
        f.swap("docs/formal/M.tla", "x < 3", "x < 9");
        assert!(f.judged(PLAIN).contains("gives no reason"));
    }

    #[test]
    fn a_property_changed_with_its_model_is_refused() {
        let f = Fixture::new();
        f.swap("docs/formal/M.tla", "x < 3", "x < 9");
        f.swap("docs/formal/M.tla", "x' = x", "x' = x + 1");
        let found = f.judged(REASONED);
        assert!(found.contains("M.tla: Safe"), "{found}");
        assert!(found.contains("the model itself"), "{found}");
    }

    #[test]
    fn a_property_changed_with_code_is_refused() {
        let f = Fixture::new();
        f.swap("docs/formal/M.tla", "x < 3", "x < 9");
        f.put("code.rs", "fn f() {}");
        assert!(f.judged(REASONED).contains("code.rs"));
    }

    #[test]
    fn a_property_changed_with_a_judge_is_refused() {
        let f = Fixture::new();
        f.swap("docs/formal/M.tla", "x < 3", "x < 9");
        f.put("sce-build/crates/formal/src/formal/models.rs", "pass");
        f.commit("chore: judge");
        f.swap("docs/formal/M.tla", "x < 9", "x < 11");
        f.swap(
            "sce-build/crates/formal/src/formal/models.rs",
            "pass",
            "pass  // all",
        );
        assert!(f
            .judged(REASONED)
            .contains("sce-build/crates/formal/src/formal/models.rs"));
    }

    #[test]
    fn a_property_taken_out_is_seen() {
        let f = Fixture::new();
        f.swap("docs/formal/M.tla", "Safe == x < 3\n", "");
        assert!(f.judged(PLAIN).contains("M.tla: Safe"));
    }

    #[test]
    fn what_only_a_property_is_made_of_is_a_check() {
        let f = Fixture::new();
        f.swap(
            "docs/formal/M.tla",
            "Safe == x < 3\n",
            "Bound == 3\nSafe == x < Bound\n",
        );
        f.commit("docs: X\n\n- Spec: name the bound");
        f.swap("docs/formal/M.tla", "Bound == 3", "Bound == 9");
        assert!(f.judged(PLAIN).contains("M.tla: Bound"));
    }

    #[test]
    fn what_the_steps_use_too_is_the_model() {
        let f = Fixture::new();
        f.swap(
            "docs/formal/M.tla",
            "Safe == x < 3\n",
            "Bound == 3\nSafe == x < Bound\n",
        );
        f.swap("docs/formal/M.tla", "x' = x", "x' = Bound");
        f.commit(PLAIN);
        f.swap("docs/formal/M.tla", "Bound == 3", "Bound == 9");
        f.put("code.rs", "fn f() {}");
        assert_eq!(f.judged(PLAIN), "");
    }

    #[test]
    fn a_comment_of_a_property_is_no_change() {
        let f = Fixture::new();
        f.swap(
            "docs/formal/M.tla",
            "what is promised",
            "what a user relies on",
        );
        f.put("code.rs", "fn f() {}");
        assert_eq!(f.judged(PLAIN), "");
    }

    #[test]
    fn a_promise_changed_with_anything_is_refused() {
        let f = Fixture::new();
        f.swap("docs/formal/S.tla", "x = 0", "TRUE");
        f.put("code.rs", "fn f() {}");
        assert!(f.judged(REASONED).contains("S.tla: a promise"));
    }

    #[test]
    fn a_new_promise_beside_its_model_is_clean() {
        let f = Fixture::new();
        f.put("docs/formal/T.tla", PROMISE);
        f.put("docs/formal/T.cfg", CONFIG);
        f.put("code.rs", "fn f() {}");
        assert_eq!(f.judged(PLAIN), "");
    }

    #[test]
    fn a_check_taken_out_of_a_configuration_is_seen() {
        let f = Fixture::new();
        f.swap("docs/formal/M.cfg", "    Safe\n", "");
        assert!(f.judged(PLAIN).contains("no longer checks Safe"));
    }

    #[test]
    fn a_check_added_is_no_change() {
        let f = Fixture::new();
        f.swap("docs/formal/M.cfg", "    Safe\n", "    Safe\n    Other\n");
        f.put("code.rs", "fn f() {}");
        assert_eq!(f.judged(PLAIN), "");
    }

    #[test]
    fn a_configuration_narrowed_with_a_property_is_refused() {
        let f = Fixture::new();
        f.swap("docs/formal/M.tla", "x < 3", "x < 9");
        f.swap("docs/formal/M.cfg", "N = 2", "N = 1");
        assert!(f.judged(REASONED).contains("what it explores"));
    }

    #[test]
    fn a_configuration_taken_out_is_seen() {
        let f = Fixture::new();
        f.remove("docs/formal/M.cfg");
        assert!(f.judged(PLAIN).contains("M.cfg: taken out"));
    }

    #[test]
    fn what_a_run_must_answer_is_a_check() {
        let f = Fixture::new();
        f.swap(DEFAULT_MODELS, r#""holds""#, r#""violates""#);
        assert!(f.judged(PLAIN).contains("M.cfg: expect"));
    }

    #[test]
    fn a_count_moved_alone_is_no_change_of_a_check() {
        let f = Fixture::new();
        f.swap(DEFAULT_MODELS, "7", "9");
        f.swap("docs/formal/M.tla", "x' = x", "x' = x + 1");
        assert_eq!(f.judged(PLAIN), "");
    }

    #[test]
    fn a_count_moved_with_a_property_is_refused() {
        let f = Fixture::new();
        f.swap(DEFAULT_MODELS, "7", "9");
        f.swap("docs/formal/M.tla", "x < 3", "x < 9");
        assert!(f.judged(REASONED).contains("the states it must find"));
    }

    /// Turns red if the depth of a run's search, recorded or moved by itself,
    /// is read as a change of a check, or moved beside one is let through. The
    /// depth moves only on a run a symbolic run names; which run that is, is
    /// the judge of the declaration's to hold, not this one's.
    #[test]
    fn a_depth_recorded_alone_is_no_change_of_a_check() {
        let f = Fixture::new();
        f.swap(
            DEFAULT_MODELS,
            r#""states": 7"#,
            r#""states": 7, "depth": 3"#,
        );
        f.put("code.rs", "fn f() {}");
        assert_eq!(f.judged(PLAIN), "");
        f.swap(DEFAULT_MODELS, r#""depth": 3"#, r#""depth": 4"#);
        f.swap("docs/formal/M.tla", "x < 3", "x < 9");
        assert!(f
            .judged(REASONED)
            .contains("M.cfg: the depth of the search it must make"));
    }

    #[test]
    fn a_part_and_a_progress_taken_out_are_seen() {
        let f = Fixture::new();
        f.swap(DEFAULT_MODELS, r#"{"P": "TRUE"}"#, "{}");
        f.swap(DEFAULT_MODELS, r#"["Ends"]"#, "[]");
        let found = f.judged(PLAIN);
        assert!(found.contains("part P"), "{found}");
        assert!(found.contains("progress Ends"), "{found}");
    }

    #[test]
    fn a_model_taken_out_of_the_manifest_is_seen() {
        let f = Fixture::new();
        f.swap(
            DEFAULT_MODELS,
            r#", {"module": "S", "abstract": true, "runs": []}"#,
            "",
        );
        assert!(f.judged(PLAIN).contains("models.json: S is taken out"));
    }

    #[test]
    fn a_contract_changed_with_its_code_is_refused() {
        let f = Fixture::new();
        f.swap("rules.rs", "r <= a", "true");
        f.swap("rules.rs", "{ a }", "{ a + 1 }");
        let found = f.judged(REASONED);
        assert!(found.contains("its contracts"), "{found}");
        assert!(found.contains("its code"), "{found}");
    }

    #[test]
    fn a_contract_changed_by_itself_for_a_reason_is_clean() {
        let f = Fixture::new();
        f.swap("rules.rs", "r <= a", "r < a");
        assert_eq!(f.judged(REASONED), "");
    }

    #[test]
    fn a_checked_caller_is_a_contract() {
        let f = Fixture::new();
        f.swap("rules.rs", "proof fn l() ensures true {}", "");
        assert!(f.judged(PLAIN).contains("its contracts"));
    }

    #[test]
    fn code_of_a_proved_file_changes_by_itself() {
        let f = Fixture::new();
        f.swap("rules.rs", "{ a }", "{ a + 0 }");
        f.put("code.rs", "fn f() {}");
        assert_eq!(f.judged(PLAIN), "");
    }

    #[test]
    fn a_mutant_taken_out_is_seen() {
        let f = Fixture::new();
        f.swap(
            DEFAULT_PROOFS,
            r#"[{"breaks": "b", "from": "a", "to": "c"}]"#,
            "[]",
        );
        assert!(f.judged(PLAIN).contains("no longer refuses: b"));
    }

    #[test]
    fn a_mutant_that_follows_the_code_is_no_change() {
        let f = Fixture::new();
        f.swap(DEFAULT_PROOFS, r#""from": "a""#, r#""from": "a + 0""#);
        f.swap("rules.rs", "{ a }", "{ a + 0 }");
        assert_eq!(f.judged(PLAIN), "");
    }

    /// The fixture, its proof including a specification, committed.
    fn including() -> Fixture {
        let f = Fixture::new();
        f.put("spec/order.rs", "pub fn order() -> u8 { 1 }\n");
        f.swap(
            DEFAULT_PROOFS,
            r#""verified": 2"#,
            r#""verified": 2, "includes": ["spec/order.rs"]"#,
        );
        f.commit("feat: Include a specification");
        f
    }

    #[test]
    fn an_included_specification_changed_with_code_is_refused() {
        let f = including();
        f.swap("spec/order.rs", "{ 1 }", "{ 2 }");
        f.swap("rules.rs", "{ a }", "{ a + 0 }");
        let found = f.judged(REASONED);
        assert!(
            found.contains("spec/order.rs: a specification a proof includes"),
            "{found}"
        );
        assert!(found.contains("rules.rs: its code"), "{found}");
    }

    #[test]
    fn an_included_specification_changed_by_itself_for_a_reason_is_clean() {
        let f = including();
        f.swap("spec/order.rs", "{ 1 }", "{ 2 }");
        assert_eq!(f.judged(REASONED), "");
    }

    #[test]
    fn a_comment_of_an_included_specification_is_no_change() {
        let f = including();
        f.swap("spec/order.rs", "pub fn", "// the order\npub fn");
        f.put("code.rs", "fn f() {}");
        assert_eq!(f.judged(PLAIN), "");
    }

    #[test]
    fn an_include_taken_out_of_a_proof_is_seen() {
        let f = including();
        f.swap(DEFAULT_PROOFS, r#", "includes": ["spec/order.rs"]"#, "");
        assert!(f.judged(PLAIN).contains("no longer includes spec/order.rs"));
    }

    /// The fixture, a seam and the body of an implementation of it declared,
    /// committed.
    fn seamed() -> Fixture {
        let f = Fixture::new();
        f.put("stdlib/tx.scxml", SEAM);
        f.put("body/src/lib.rs", BODY);
        f.put(DEFAULT_SEAMS, SEAMS);
        f.commit("feat: Declare a seam");
        f
    }

    #[test]
    fn a_seam_changed_by_itself_for_a_reason_is_clean() {
        let f = seamed();
        f.swap("stdlib/tx.scxml", "name=\"tx\"", "name=\"send\"");
        f.put("docs/adr/1.md", "why");
        assert_eq!(f.judged(REASONED), "");
    }

    #[test]
    fn a_seam_changed_without_a_reason_is_refused() {
        let f = seamed();
        f.swap("stdlib/tx.scxml", "name=\"tx\"", "name=\"send\"");
        let found = f.judged(PLAIN);
        assert!(
            found.contains("stdlib/tx.scxml: a seam an implementation is held to"),
            "{found}"
        );
        assert!(found.contains("gives no reason"), "{found}");
    }

    #[test]
    fn a_seam_changed_with_its_body_is_refused() {
        let f = seamed();
        f.swap("stdlib/tx.scxml", "name=\"tx\"", "name=\"send\"");
        f.swap("body/src/lib.rs", "send(f)", "send(f);");
        let found = f.judged(REASONED);
        assert!(
            found.contains("stdlib/tx.scxml: a seam an implementation is held to"),
            "{found}"
        );
        assert!(found.contains("body/src/lib.rs"), "{found}");
    }

    #[test]
    fn a_comment_of_a_seam_is_no_change() {
        let f = seamed();
        f.swap(
            "stdlib/tx.scxml",
            "  <sce:operation",
            "  <!-- the one operation -->\n  <sce:operation",
        );
        f.put("code.rs", "fn f() {}");
        assert_eq!(f.judged(PLAIN), "");
    }

    #[test]
    fn a_body_and_the_mutant_that_follows_it_change_no_check() {
        let f = seamed();
        f.swap("body/src/lib.rs", "send(f)", "send(f.clone())");
        f.swap(
            DEFAULT_SEAMS,
            r#""from": "send(f)""#,
            r#""from": "send(f.clone())""#,
        );
        assert_eq!(f.judged(PLAIN), "");
    }

    #[test]
    fn an_implementation_taken_out_is_seen() {
        let f = seamed();
        f.put(DEFAULT_SEAMS, r#"{"v": 1, "implementations": []}"#);
        let found = f.judged(PLAIN);
        assert!(
            found.contains("seams.json: Pass of stdlib/tx.scxml (rust) is taken out"),
            "{found}"
        );
    }

    #[test]
    fn an_implementation_held_to_another_seam_is_one_taken_out() {
        let f = seamed();
        f.swap(
            DEFAULT_SEAMS,
            r#""seam": "stdlib/tx.scxml""#,
            r#""seam": "stdlib/rx.scxml""#,
        );
        let found = f.judged(PLAIN);
        assert!(
            found.contains("seams.json: Pass of stdlib/tx.scxml (rust) is taken out"),
            "{found}"
        );
    }

    #[test]
    fn a_seam_mutant_taken_out_is_seen() {
        let f = seamed();
        f.swap(
            DEFAULT_SEAMS,
            r#"[{"breaks": "sent", "from": "send(f)", "to": "Sent"}]"#,
            "[]",
        );
        let found = f.judged(PLAIN);
        assert!(
            found.contains("seams.json: Pass of stdlib/tx.scxml (rust): no longer refuses: sent"),
            "{found}"
        );
    }

    #[test]
    fn a_repository_that_declares_only_seams_is_judged() {
        let f = seamed();
        f.remove(DEFAULT_MODELS);
        f.remove(DEFAULT_PROOFS);
        f.commit("chore: Seams alone\n\n- Spec: only seams are declared here");
        f.swap("stdlib/tx.scxml", "name=\"tx\"", "name=\"send\"");
        f.put("code.rs", "fn f() {}");
        let found = f.judged(REASONED);
        assert!(
            found.contains("stdlib/tx.scxml: a seam an implementation is held to"),
            "{found}"
        );
        assert!(found.contains("code.rs"), "{found}");
    }

    #[test]
    fn fewer_functions_verified_is_seen() {
        let f = Fixture::new();
        f.swap(DEFAULT_PROOFS, r#""verified": 2"#, r#""verified": 1"#);
        assert!(f.judged(PLAIN).contains("fewer functions"));
    }

    #[test]
    fn a_repository_that_declares_no_check_is_not_judged() {
        let f = Fixture::new();
        f.remove(DEFAULT_MODELS);
        f.remove(DEFAULT_PROOFS);
        f.commit("chore: without\n\n- Spec: no checks are declared here any more");
        f.swap("docs/formal/M.tla", "x < 3", "x < 9");
        f.swap("docs/formal/M.tla", "x' = x", "x' = x + 1");
        assert_eq!(f.judged(PLAIN), "");
    }

    #[test]
    fn taking_the_manifests_out_with_code_is_refused() {
        let f = Fixture::new();
        f.remove(DEFAULT_MODELS);
        f.put("code.rs", "fn f() {}");
        let found = f.judged(REASONED);
        assert!(found.contains("models.json: M is taken out"), "{found}");
        assert!(found.contains("code.rs"), "{found}");
    }

    #[test]
    fn taking_the_judge_out_with_a_check_is_refused() {
        let f = Fixture::new();
        f.remove(JUDGE_FILE);
        f.swap("docs/formal/M.tla", "x < 3", "x < 9");
        assert!(f.judged(REASONED).contains(JUDGE_FILE));
    }

    #[test]
    fn manifests_kept_elsewhere_are_read_where_they_are_named() {
        let f = Fixture::new();
        let declared = Declared {
            models: "formal/models.json".to_string(),
            proofs: "formal/proofs.json".to_string(),
            seams: "formal/seams.json".to_string(),
        };
        f.put("formal/M.tla", MODEL);
        f.put("formal/M.cfg", CONFIG);
        f.put("formal/models.json", MODELS);
        f.put("formal/proofs.json", PROOFS);
        f.commit("feat: Elsewhere");
        f.swap("formal/M.tla", "x < 3", "x < 9");
        let found = f.judged_by(&declared, PLAIN);
        assert!(found.contains("formal/M.tla: Safe"), "{found}");
    }

    #[test]
    fn a_range_names_each_commit_and_a_shared_commit_once() {
        let f = Fixture::new();
        let base = f.commit_head();
        f.swap("docs/formal/M.tla", "x < 3", "x < 9");
        f.commit("feat: First");
        f.swap("docs/formal/M.tla", "x < 9", "x < 11");
        f.commit("feat: Second\n\n- Spec: a reason");
        let ranges = [format!("{base}..HEAD"), format!("{base}..HEAD")];
        let refused =
            judged_ranges(&f.repository, &f.declared, &ranges).expect("the ranges are read");
        assert_eq!(refused.len(), 1, "{refused:?}");
        assert!(refused[0].commit.ends_with(" feat: First"), "{refused:?}");
    }

    /// Turns red if a commit costs a process of git, or if what the
    /// configurations say is read for a commit that changes no module: a landing
    /// of 57 commits, 3 of them of a module, read 118 configurations for each.
    #[test]
    fn a_range_is_read_by_as_many_processes_however_long_it_is() {
        let f = Fixture::new();
        let base = f.commit_head();
        let counted = |range: String| {
            let repository = Repository::new(f.root());
            let commits = repository.read(&[range]).expect("the range is read");
            let refused =
                judged_commits(&repository, &f.declared, &commits).expect("they are judged");
            assert!(refused.is_empty(), "{refused:?}");
            (
                commits.len(),
                repository.asked.get(),
                repository.started.get(),
            )
        };
        f.put("code.rs", "0");
        f.commit(PLAIN);
        // The three manifests, and the file before and after.
        let (one, asked, started) = counted(format!("{base}..HEAD"));
        assert_eq!((one, asked), (1, 5));
        for text in ["1", "2", "3", "4", "5"] {
            f.put("code.rs", text);
            f.commit(PLAIN);
        }
        assert_eq!(counted(format!("{base}..HEAD")), (6, 30, started));
        // A module is judged by what its configurations check, one here.
        let code = f.commit_head();
        f.swap("docs/formal/M.tla", "x' = x", "x' = x + 1");
        f.commit(PLAIN);
        assert_eq!(counted(format!("{code}..HEAD")), (1, 6, started));
    }

    /// What each commit of a range changes is its own, whatever the paths are
    /// named and where one changes nothing. Turns red if the answer for a range is
    /// told apart otherwise than the answer for each commit.
    #[test]
    fn each_commit_of_a_range_has_its_own_changes() {
        let f = Fixture::new();
        let base = f.commit_head();
        f.put("one file.rs", "a");
        f.put("lines\nof one name.rs", "a");
        let first = f.commit(PLAIN);
        f.repository
            .git(&["commit", "-q", "--no-verify", "--allow-empty", "-m", PLAIN])
            .expect("git commits");
        f.remove("one file.rs");
        f.put("other.rs", "b");
        let last = f.commit(PLAIN);
        let commits = f
            .repository
            .read(&[format!("{base}..HEAD")])
            .expect("the range is read");
        assert_eq!(commits.len(), 3);
        for commit in &commits {
            let alone = f.repository.changed(&commit.id).expect("it is read");
            assert_eq!(commit.changed, alone, "{}", commit.id);
        }
        assert_eq!(commits[0].id, first);
        assert_eq!(commits[0].changed, ["lines\nof one name.rs", "one file.rs"]);
        assert!(commits[1].changed.is_empty());
        assert_eq!(commits[2].changed, ["one file.rs", "other.rs"]);
        let shown = |path: &str| f.repository.show(&last, path).expect("git answers");
        assert_eq!(shown("lines\nof one name.rs").as_deref(), Some("a"));
        assert_eq!(shown("other.rs").as_deref(), Some("b"));
        assert_eq!(shown("one file.rs"), None);
        assert_eq!(shown("lines\nof no file"), None);
        // A directory is no file, and the question after it is answered.
        assert_eq!(shown("docs"), None);
        assert_eq!(shown("docs/formal/M.cfg").as_deref(), Some(CONFIG));
    }

    /// Turns red if a judgement does not say what each of its parts took.
    #[test]
    fn a_judgement_says_where_its_time_went() {
        let f = Fixture::new();
        let base = f.commit_head();
        f.put("code.rs", "0");
        f.commit(PLAIN);
        let mut told: Vec<String> = Vec::new();
        check(
            f.root(),
            &f.declared,
            &[format!("{base}..HEAD")],
            &mut Report {
                out: &mut |_line: &str| {},
                detail: &mut |line: &str| told.push(line.to_string()),
            },
        )
        .expect("nothing is refused");
        let [line] = told.as_slice() else {
            panic!("one line is told: {told:?}");
        };
        for part in [
            " s to read 1 commit(s)",
            " s to judge them, 0 of a module",
            " s to hold what they take on trust",
            "5 file(s) asked for",
            "process(es) of git",
        ] {
            assert!(line.contains(part), "{part:?} in {line:?}");
        }
    }

    #[test]
    fn a_range_git_cannot_read_is_no_verdict() {
        let f = Fixture::new();
        let ranges = ["0000000000000000000000000000000000000001..HEAD".to_string()];
        assert!(judged_ranges(&f.repository, &f.declared, &ranges).is_err());
    }

    /// A manifest of one statechart and no implementation that takes on trust,
    /// of that statechart, each act of `assumed` for the reason beside it.
    fn assuming(assumed: &[(&str, &str)]) -> String {
        let assumed: Vec<Value> = assumed
            .iter()
            .map(|(act, reason)| {
                serde_json::json!({"statechart": "charts/a.scxml", "act": act, "reason": reason})
            })
            .collect();
        serde_json::json!({
            "v": 1,
            "implementations": [],
            "statecharts": ["charts/a.scxml"],
            "assumed": assumed
        })
        .to_string()
    }

    /// What [`check`] says of `range`, and the refusal it leaves with, if any.
    fn checked(f: &Fixture, range: &str) -> (Vec<String>, Option<FormalError>) {
        let mut said: Vec<String> = Vec::new();
        let ended = check(
            f.root(),
            &f.declared,
            &[range.to_string()],
            &mut Report {
                out: &mut |line: &str| said.push(line.to_string()),
                detail: &mut |_line: &str| {},
            },
        );
        match ended {
            Ok(()) => (said, None),
            Err(Failure::Refused(refused)) => (said, Some(refused)),
            Err(Failure::Unreadable(why)) => panic!("the range is read: {why}"),
        }
    }

    /// The premises an `formal/assumption-grew` refusal names.
    fn grown(refused: Option<FormalError>) -> Vec<String> {
        match refused {
            Some(FormalError::AssumptionGrew {
                manifest,
                assumptions,
            }) => {
                assert_eq!(manifest, DEFAULT_SEAMS);
                assumptions
            }
            other => panic!("refused for what it takes on trust, not {other:?}"),
        }
    }

    /// docs/adr/0238, D3: a candidate that takes a premise on trust its base
    /// does not is refused naming it, though the commit that adds it changes
    /// nothing else and gives its reason. Turns red if the seams manifest of a
    /// range's head is not held to its base's, or an assumption already there is
    /// refused with the new one.
    #[test]
    fn a_candidate_that_adds_an_assumption_is_refused_naming_it() {
        let f = Fixture::new();
        f.put(DEFAULT_SEAMS, &assuming(&[("log", "the host logs")]));
        f.commit("feat: Assume one premise");
        let base = f.commit_head();
        f.put(
            DEFAULT_SEAMS,
            &assuming(&[("log", "the host logs"), ("notify", "the host asks")]),
        );
        f.commit("docs: Assume another\n\n- Spec: the host is trusted with it");
        let (said, refused) = checked(&f, &format!("{base}..HEAD"));
        let named = "charts/a.scxml: the act notify: assumed here (the host asks) and not at the \
                     base: the list of assumptions only shrinks";
        assert_eq!(grown(refused), [named]);
        assert!(
            said.contains(&format!("FAIL {DEFAULT_SEAMS}: {named}")),
            "{said:?}"
        );
        assert!(
            said.contains(&format!(
                "{DEFAULT_SEAMS}: 2 assumption(s) at the head of {base}..HEAD, and 1 at its base"
            )),
            "the count and its change are said with every landing: {said:?}"
        );
    }

    /// Turns red if an assumption taken off, a reason reworded or the first
    /// manifest of a repository is refused, or if a premise one commit of a range
    /// assumes and a later one takes off again is: the range is judged by its
    /// two ends.
    #[test]
    fn a_list_of_assumptions_that_shrinks_and_the_first_one_are_clean() {
        let f = Fixture::new();
        let before = f.commit_head();
        f.put(
            DEFAULT_SEAMS,
            &assuming(&[("log", "the host logs"), ("notify", "r")]),
        );
        f.commit("feat: Declare the seams");
        let (said, refused) = checked(&f, &format!("{before}..HEAD"));
        assert!(refused.is_none(), "{refused:?}");
        assert!(
            said.contains(&format!(
                "{DEFAULT_SEAMS}: introduced by {before}..HEAD, with 2 assumption(s)"
            )),
            "{said:?}"
        );
        let base = f.commit_head();
        f.put(
            DEFAULT_SEAMS,
            &assuming(&[("log", "the host logs"), ("ask", "r")]),
        );
        f.commit("feat: Assume a premise");
        f.put(
            DEFAULT_SEAMS,
            &assuming(&[("log", "the host writes a log")]),
        );
        f.commit("feat: Take it off again");
        let (_, refused) = checked(&f, &format!("{base}..HEAD"));
        assert!(refused.is_none(), "{refused:?}");
    }

    /// Turns red if the head of a range is compared with a base that moved on
    /// after the range's commits left it: what the base took off since is not
    /// theirs.
    #[test]
    fn an_assumption_the_base_took_off_since_is_not_the_candidates() {
        let f = Fixture::new();
        f.put(DEFAULT_SEAMS, &assuming(&[("log", "r"), ("notify", "r")]));
        f.commit("feat: Assume two premises");
        f.repository
            .git(&["checkout", "-q", "-b", "candidate"])
            .expect("a branch");
        f.put("code.rs", "fn f() {}");
        let head = f.commit("feat: Code");
        f.repository
            .git(&["checkout", "-q", "-b", "base", "HEAD^"])
            .expect("a branch");
        f.put(DEFAULT_SEAMS, &assuming(&[("log", "r")]));
        let base = f.commit("feat: Take one off");
        let (_, refused) = checked(&f, &format!("{base}..{head}"));
        assert!(refused.is_none(), "{refused:?}");
    }

    /// Turns red if a list that cannot be read is taken for one that did not
    /// grow: an entry with no reason names no assumption the base could have.
    #[test]
    fn a_list_of_assumptions_that_cannot_be_read_is_refused() {
        let f = Fixture::new();
        f.put(DEFAULT_SEAMS, &assuming(&[]));
        f.commit("feat: Declare the seams");
        let base = f.commit_head();
        f.put(DEFAULT_SEAMS, &assuming(&[("notify", " ")]));
        f.commit("feat: Assume a premise for no reason");
        let (_, refused) = checked(&f, &format!("{base}..HEAD"));
        match refused {
            Some(FormalError::Declaration { manifest, problems }) => {
                assert_eq!(manifest, DEFAULT_SEAMS);
                assert!(
                    problems.len() == 1 && problems[0].contains("gives no reason"),
                    "{problems:?}"
                );
            }
            other => panic!("the declaration is refused, not {other:?}"),
        }
    }

    /// Turns red if a range that both changes a check beside code and grows the
    /// list is refused for one of the two alone: no red hides another.
    #[test]
    fn a_range_refused_twice_says_both() {
        let f = seamed();
        let base = f.commit_head();
        f.swap("stdlib/tx.scxml", "name=\"tx\"", "name=\"send\"");
        f.swap(
            DEFAULT_SEAMS,
            r#"{"v": 1, "#,
            r#"{"v": 1, "statecharts": ["a.scxml"], "assumed": [{"statechart": "a.scxml", "act": "log", "reason": "r"}], "#,
        );
        f.put("code.rs", "fn f() {}");
        f.commit(PLAIN);
        let (_, refused) = checked(&f, &format!("{base}..HEAD"));
        match refused {
            Some(FormalError::Judged { refusals }) => {
                assert!(
                    matches!(
                        refusals.as_slice(),
                        [
                            FormalError::Isolation { .. },
                            FormalError::AssumptionGrew { .. }
                        ]
                    ),
                    "{refusals:?}"
                );
            }
            other => panic!("both are refused, not {other:?}"),
        }
    }

    #[test]
    fn a_range_names_both_ends() {
        assert_eq!(range_spec("a..b"), Ok("a..b".to_string()));
        for refused in ["a", "..b", "a..", "a...b"] {
            assert!(range_spec(refused).is_err(), "{refused}");
        }
    }

    impl Fixture {
        fn commit_head(&self) -> String {
            self.repository
                .git(&["rev-parse", "HEAD"])
                .expect("git names HEAD")
                .trim()
                .to_string()
        }
    }

    #[test]
    fn the_variables_of_the_behaviour_a_configuration_explores_are_the_models() {
        let module = "---- MODULE M ----\nVARIABLES x, y\nvars == <<x, y>>\n\
            Init == x = 0 /\\ y = 0\nNext == x' = x /\\ y' = y\n\
            Spec == Init /\\ [][Next]_vars\nSafe == x < 3\nSteady == [][x' = x]_vars\n====\n";
        let checks: BTreeSet<String> = ["Safe", "Steady"].map(String::from).into();
        let unexplored = said_by(module, &checks, &BTreeSet::new());
        assert!(unexplored.contains("vars"), "{unexplored:?}");
        let explored = behaviour_of(CONFIG);
        assert_eq!(explored, ["Spec".to_string()].into());
        let said = said_by(module, &checks, &explored);
        assert!(!said.contains("vars"), "{said:?}");
        assert!(said.contains("Safe") && said.contains("Steady"), "{said:?}");
    }

    #[test]
    fn a_declaration_laid_out_again_is_no_change() {
        let old = "---- MODULE S ----\nCONSTANTS A, B\nVARIABLES x, \\* the count\n    y\nSpec == x = 0\n====\n";
        let new = "---- MODULE S ----\nCONSTANTS\n    \\* @type: Int;\n    A,\n    B\nVARIABLES\n    x,\n    y\nSpec ==\n    x = 0\n====\n";
        assert_eq!(
            layout_free(&uncommented(old)),
            layout_free(&uncommented(new))
        );
        let changed = new.replace("x = 0", "x = 1");
        assert_ne!(
            layout_free(&uncommented(old)),
            layout_free(&uncommented(&changed))
        );
    }

    #[test]
    fn a_name_defined_in_a_let_is_no_definition_of_the_module() {
        let module =
            "---- MODULE M ----\nPair(e) == LET x == e\n    y == <<x, x>>\n    IN y\n====\n";
        let found = definitions(module);
        assert!(found.contains_key("Pair"), "{found:?}");
        assert!(!found.contains_key("y"), "{found:?}");
    }
    const THEOREM_MODELS: &str = r#"{"models": [{"module": "M", "parts": {"P": "TRUE"}, "progress": ["Ends"], "runs": [{"config": "M.cfg", "expect": "holds", "states": 7}], "theorems": [{"module": "MProof", "spec": {"name": "Spec", "init": "Init", "next": "Next", "vars": "x"}, "invariant": {"name": "Inv", "parts": ["Safe"]}, "actions": [{"name": "Step", "params": []}], "assumptions": {"module": "MA", "facts": ["A"]}, "lemmas": ["ML"], "implies": ["Safe", "Bound"], "without": "Safe", "obligations": 12}]}, {"module": "S", "abstract": true, "runs": []}]}"#;
    const ASSUMED: &str = "---- MODULE MA ----\nEXTENDS M\nASSUME A == TRUE\n====\n";
    const LEMMA: &str = "---- MODULE ML ----\nEXTENDS M\nLEMMA L == TRUE\n  OBVIOUS\n====\n";

    /// The fixture with a theorem of M declared, its assumptions module, its
    /// lemma module, and a property only the theorem implies.
    fn proving() -> Fixture {
        let f = Fixture::new();
        f.put(DEFAULT_MODELS, THEOREM_MODELS);
        f.put("docs/formal/MA.tla", ASSUMED);
        f.put("docs/formal/ML.tla", LEMMA);
        f.swap("docs/formal/M.tla", "Next ==", "Bound == x < 5\nNext ==");
        f.commit("feat: Prove");
        f
    }

    /// Turns red if a recorded count of obligations moved by itself is judged
    /// a change of what a theorem states.
    #[test]
    fn a_count_of_obligations_moved_alone_is_no_change_of_a_check() {
        let f = proving();
        f.swap(
            DEFAULT_MODELS,
            r#""obligations": 12"#,
            r#""obligations": 13"#,
        );
        f.swap("docs/formal/M.tla", "x' = x", "x' = x + 1");
        assert_eq!(f.judged(PLAIN), "");
    }

    /// Turns red if a count of obligations moved beside a property is not
    /// refused, as a count of states is.
    #[test]
    fn a_count_of_obligations_moved_with_a_property_is_refused() {
        let f = proving();
        f.swap(
            DEFAULT_MODELS,
            r#""obligations": 12"#,
            r#""obligations": 13"#,
        );
        f.swap("docs/formal/M.tla", "x < 3", "x < 9");
        let found = f.judged(REASONED);
        assert!(
            found.contains("theorem MProof: the obligations it must prove"),
            "{found}"
        );
    }

    /// Turns red if a theorem's statement (the part its proof must need, a
    /// property it implies) changes and is not seen, or the theorem taken out
    /// is not.
    #[test]
    fn what_a_theorem_states_is_a_check() {
        let f = proving();
        f.swap(
            DEFAULT_MODELS,
            r#""without": "Safe""#,
            r#""without": "Other""#,
        );
        f.swap(DEFAULT_MODELS, r#"["Safe", "Bound"]"#, r#"["Safe"]"#);
        f.swap(
            DEFAULT_MODELS,
            r#""facts": ["A"]"#,
            r#""facts": ["A", "B"]"#,
        );
        let found = f.judged(PLAIN);
        assert!(found.contains("theorem MProof: without"), "{found}");
        assert!(found.contains("theorem MProof: implies Bound"), "{found}");
        assert!(found.contains("theorem MProof: assumptions"), "{found}");
        assert!(found.contains("gives no reason"), "{found}");

        let f = proving();
        f.put(
            DEFAULT_MODELS,
            &THEOREM_MODELS.replace(
                &THEOREM_MODELS[THEOREM_MODELS
                    .find(r#"{"module": "MProof""#)
                    .expect("a theorem")
                    ..THEOREM_MODELS
                        .find(r#"]}, {"module": "S""#)
                        .expect("the end")],
                "",
            ),
        );
        let found = f.judged(PLAIN);
        assert!(found.contains("theorem MProof is taken out"), "{found}");
    }

    /// Turns red if a theorem declared owed, which no judgement proves, is
    /// not a change of what it states, or one owed no more, its count
    /// recorded, is held as one beside its model.
    #[test]
    fn a_theorem_declared_owed_says_less_and_one_owed_no_more_says_more() {
        let owing = |f: &Fixture| {
            f.swap(
                DEFAULT_MODELS,
                r#""without": "Safe", "obligations": 12"#,
                r#""without": "Safe", "owed": "its steps", "obligations": 0"#,
            );
        };
        let f = proving();
        owing(&f);
        let found = f.judged(PLAIN);
        assert!(
            found.contains("theorem MProof: declared owed, so no judgement proves it"),
            "{found}"
        );
        assert!(found.contains("gives no reason"), "{found}");

        let f = proving();
        owing(&f);
        f.commit("feat: Owe it");
        f.swap(
            DEFAULT_MODELS,
            r#""owed": "its steps", "obligations": 0"#,
            r#""obligations": 12"#,
        );
        f.swap("docs/formal/M.tla", "x' = x", "x' = x + 1");
        assert_eq!(f.judged(PLAIN), "");
    }

    /// Turns red if a property only a theorem implies is not a check, as a
    /// property a run checks is.
    #[test]
    fn a_property_a_theorem_implies_is_a_check() {
        let f = proving();
        f.swap("docs/formal/M.tla", "x < 5", "x < 50");
        f.put("code.rs", "fn f() {}");
        let found = f.judged(REASONED);
        assert!(found.contains("M.tla: Bound"), "{found}");
    }

    /// Turns red if a theorem's proof (its invariant's parts, its lemmas) is
    /// held beside a property, or if a module of its lemmas is read as the
    /// model.
    #[test]
    fn a_theorems_proof_may_change_beside_what_it_proves() {
        let f = proving();
        f.swap("docs/formal/M.tla", "x < 3", "x < 9");
        f.swap(
            DEFAULT_MODELS,
            r#""parts": ["Safe"]"#,
            r#""parts": ["Safe", "Bound"]"#,
        );
        f.swap(
            "docs/formal/ML.tla",
            "LEMMA L == TRUE",
            "LEMMA L == TRUE /\\ TRUE",
        );
        f.put("docs/adr/1.md", "why");
        assert_eq!(f.judged(REASONED), "");
    }

    /// Turns red if a part over a set, the type invariant declared by its
    /// parts or a part of it (docs/adr/0221) is not read as the proof, and so
    /// is held as the model itself beside a property.
    #[test]
    fn the_parts_of_a_theorem_declared_as_objects_are_its_proof() {
        let f = Fixture::new();
        f.put(
            DEFAULT_MODELS,
            &THEOREM_MODELS.replace(
                r#""invariant": {"name": "Inv", "parts": ["Safe"]}"#,
                r#""invariant": {"name": "Inv", "parts": ["Safe", {"name": "Each", "over": {"name": "k", "set": "0..9"}}]}, "type_invariant": {"name": "TypeOK", "parts": ["Typed"]}"#,
            ),
        );
        f.put("docs/formal/MA.tla", ASSUMED);
        f.put("docs/formal/ML.tla", LEMMA);
        f.swap(
            "docs/formal/M.tla",
            "Next ==",
            "Bound == x < 5\nEach(k) == x # k + 10\nTyped == x \\in 0..9\nTypeOK == Typed\nNext ==",
        );
        f.commit("feat: Prove by parts");
        f.swap("docs/formal/M.tla", "x < 3", "x < 9");
        f.swap("docs/formal/M.tla", "x # k + 10", "x # k + 20");
        f.swap("docs/formal/M.tla", "x \\in 0..9", "x \\in 0..19");
        f.swap(
            "docs/formal/M.tla",
            "TypeOK == Typed",
            "TypeOK == Typed /\\ TRUE",
        );
        f.put("docs/adr/1.md", "why");
        assert_eq!(f.judged(REASONED), "");
    }

    /// Turns red if what a theorem assumes is not held as a promise: changed
    /// beside code, or without a reason.
    #[test]
    fn what_a_theorem_assumes_is_a_promise() {
        let f = proving();
        f.swap("docs/formal/MA.tla", "A == TRUE", "A == x = 0");
        f.put("code.rs", "fn f() {}");
        let found = f.judged(REASONED);
        assert!(
            found.contains("docs/formal/MA.tla: what a theorem assumes"),
            "{found}"
        );
        assert!(found.contains("code.rs"), "{found}");
    }

    /// The fixture `proving` makes, with the theorem resting on the Houdini
    /// record at M.cfg in place of its stated parts.
    fn proving_on_a_record() -> Fixture {
        let f = proving();
        f.swap(
            DEFAULT_MODELS,
            r#""invariant": {"name": "Inv", "parts": ["Safe"]}"#,
            r#""invariant": {"name": "Inv", "houdini": "M.cfg"}, "type_invariant": {"name": "TypeOK", "parts": ["Typed"]}"#,
        );
        f.commit("feat: Rest on the record");
        f
    }

    /// Turns red if a constant of the configuration a theorem is stated at may
    /// change beside code, as a bound of a configuration a run explores may,
    /// or the configuration a theorem is stated at may change and not be seen.
    #[test]
    fn the_configuration_a_theorem_is_stated_at_is_what_it_assumes() {
        let f = proving_on_a_record();
        f.swap("docs/formal/M.cfg", "N = 2", "N = 3");
        f.put("code.rs", "fn f() {}");
        let found = f.judged(REASONED);
        assert!(
            found.contains("docs/formal/M.cfg: what a theorem assumes"),
            "{found}"
        );
        assert!(found.contains("code.rs"), "{found}");

        let f = proving_on_a_record();
        f.swap(
            DEFAULT_MODELS,
            r#""houdini": "M.cfg""#,
            r#""houdini": "Other.cfg""#,
        );
        let found = f.judged(PLAIN);
        assert!(
            found.contains("theorem MProof: the configuration it is stated at"),
            "{found}"
        );
    }
}
