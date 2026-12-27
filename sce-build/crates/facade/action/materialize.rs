// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A tree written into a directory from its actions (ADR 0097, section 4):
//! `sce-codegen materialize <tree> --into <dir>` and the build hooks of each
//! language call this, and nothing else writes a generated tree.
//!
//! The tree is written at the paths it has under the checkout's root, beneath
//! `into`: each generation's kept files where the manifest places them, then
//! the index files over what was placed, then the formatter over the
//! directories it keeps. The formatter is an action of its own, keyed on the
//! bytes it is given, its version and its settings, so a tree whose
//! generations all hit formats nothing either.
//!
//! The generations go on side by side, as many at once as [`Jobs`] says, and
//! nothing is placed before the last of them ended: each reads the checkout as
//! it stood before the tree, so the tree does not depend on which of them
//! ended first. What was placed, recorded and refused follows the order of the
//! manifest. Several trees written together are one such list
//! ([`obtain_all`]), and placed in their order.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command as Process;

use super::generation::{GenerationError, Generator, Produced, Provenance};
use super::input_root::{input_root, InputFile};
use super::jobs::Jobs;
use super::reapi::{platform, Action, ActionResult, Command, Digest, OutputFile, Property};
use super::store::ContentStore;
use super::tree::{
    matches_components, matching, wildcard, ExpandedTree, FormatTool, Kind, PlacedGeneration,
};

/// What a materialization did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Every file written, relative to `into`.
    pub files: BTreeSet<String>,
    /// Generations and format passes the store answered.
    pub hits: usize,
    /// Generations and format passes that ran.
    pub runs: usize,
    /// Every file a generation of the tree read, relative to the checkout's
    /// root ([`super::generation::Produced::reads`]).
    pub reads: BTreeSet<String>,
    /// Every file a generation of the tree looked for and did not find,
    /// relative to the checkout's root.
    pub absent: BTreeSet<String>,
    /// The digest of each file a generation of the tree read, by its path
    /// relative to the checkout's root.
    pub inputs: BTreeMap<String, Digest>,
    /// Every action the tree was made by, generations first in the order the
    /// manifest declares them, then the format passes.
    pub actions: Vec<ActionRecord>,
    /// The arguments of each generation whose member the backend declined
    /// by name (`skip_unsupported`), so that no file of the tree is its.
    pub declined: Vec<String>,
}

/// One action of a materialization, by its key and the roots of what it read
/// and what it wrote.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionRecord {
    pub kind: ActionKind,
    /// The action key.
    pub key: Digest,
    /// The Merkle root of the action's inputs.
    pub input_root: Digest,
    /// The Merkle root of the files the action produced, by their paths
    /// relative to its output directory: a generation's own output, or the
    /// files a format pass rewrote, relative to the directory it formatted.
    pub output_root: Digest,
}

/// What an action of a materialization was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActionKind {
    /// A generator invocation, by its arguments as the manifest declares
    /// them (the output directory spelled `{out}`).
    Generation { arguments: Vec<String> },
    /// A format pass of `tool` over `directory`, relative to the directory
    /// the tree was written into.
    Format {
        tool: &'static str,
        directory: String,
    },
}

/// Add the digests of `read` to `into`. A path `into` holds already with
/// another digest is returned: two generations of one materialization read
/// it with different bytes, so the tree is of no one state of the checkout.
fn record_inputs(
    into: &mut BTreeMap<String, Digest>,
    read: &BTreeMap<String, Digest>,
) -> Result<(), String> {
    for (path, digest) in read {
        match into.get(path) {
            Some(held) if held != digest => return Err(path.clone()),
            Some(_) => {}
            None => {
                into.insert(path.clone(), digest.clone());
            }
        }
    }
    Ok(())
}

/// The Merkle root of `files`, each a digest and whether it is executable,
/// by its path with `/` between components.
fn root_of<'a>(
    files: impl IntoIterator<Item = (&'a String, &'a Digest, bool)>,
) -> Result<Digest, String> {
    let files: BTreeMap<String, InputFile> = files
        .into_iter()
        .map(|(path, digest, is_executable)| {
            (
                path.clone(),
                InputFile {
                    digest: digest.clone(),
                    is_executable,
                },
            )
        })
        .collect();
    input_root(&files)
        .map(|root| root.digest)
        .map_err(|e| e.to_string())
}

/// Why a tree was not written.
#[derive(Debug, thiserror::Error)]
pub enum MaterializeError {
    #[error("{0}")]
    Io(#[from] io::Error),
    #[error("tree `{tree}`: {source}")]
    Generation {
        tree: String,
        source: GenerationError,
    },
    #[error(
        "tree `{tree}`: {path} is written by two generations with different bytes \
         (`{first}` and `{second}`)"
    )]
    Collision {
        tree: String,
        path: String,
        first: String,
        second: String,
    },
    #[error("tree `{tree}`: the store lost {digest} between storing and reading it")]
    Lost { tree: String, digest: Digest },
    #[error(
        "tree `{tree}`: {path} changed between two generations that read it, so the tree is \
         of no one state of the checkout; materialize it again"
    )]
    InputMoved { tree: String, path: String },
    #[error(
        "tree `{tree}`: `{arguments}` reads {path}, which the tree writes ({writer}), so what \
         the tree holds would depend on what the checkout held of it before; generate from \
         what {path} is made from"
    )]
    ReadsItself {
        tree: String,
        arguments: String,
        path: String,
        /// What of the tree writes `path`: an action, or the index of a
        /// directory.
        writer: String,
    },
    #[error("tree `{tree}`: {detail}")]
    Invalid { tree: String, detail: String },
    #[error("tree `{tree}`: {tool} failed on {dir}:\n{stderr}")]
    Format {
        tree: String,
        tool: &'static str,
        dir: String,
        stderr: String,
    },
}

/// The exit status of `generate/unsupported-feature`: the backend declines a
/// document it does not lower yet, by name (the exit statuses of
/// SCE_ERROR_CONTRACT.md).
const UNSUPPORTED_FEATURE: i32 = 7;

/// Write `tree` into `into` from its actions, through `store`, as many of them
/// at once as `jobs` says.
pub fn materialize(
    generator: &Generator,
    store: &dyn ContentStore,
    jobs: &Jobs,
    tree: &ExpandedTree,
    into: &Path,
) -> Result<Report, MaterializeError> {
    let mut obtained = obtain_all(generator, store, jobs, std::slice::from_ref(tree))?;
    let obtained = obtained.pop().expect("one answer for one tree");
    place(generator, store, tree, obtained, into)
}

/// What the actions of one tree wrote, in the order of its manifest, and
/// nothing of it placed yet ([`place`]): `None` for a member the backend
/// declined by name.
pub struct Obtained(Vec<Option<(Produced, Contents)>>);

/// The actions of each of `trees`, through `store`, as many at once as `jobs`
/// says, whichever tree they are of: a tree that is one long action has the
/// next one's beside it. Nothing is placed, so each action reads the checkout
/// as it stood before the first of the trees. The refusal reported is the
/// first in the order of the trees and of each manifest.
pub fn obtain_all(
    generator: &Generator,
    store: &dyn ContentStore,
    jobs: &Jobs,
    trees: &[ExpandedTree],
) -> Result<Vec<Obtained>, MaterializeError> {
    let actions: Vec<(&ExpandedTree, &PlacedGeneration)> = trees
        .iter()
        .flat_map(|tree| tree.generations.iter().map(move |action| (tree, action)))
        .collect();
    let mut obtained = jobs
        .in_order(&actions, |(tree, placed_generation)| {
            match obtain(generator, store, &tree.name, placed_generation) {
                Ok(obtained) => Ok(Some(obtained)),
                // The backend declines the member by name: it lowers some of
                // what the set holds and says which, so the member is not the
                // tree's.
                Err(MaterializeError::Generation {
                    source:
                        GenerationError::Refused {
                            status: UNSUPPORTED_FEATURE,
                            ..
                        },
                    ..
                }) if placed_generation.skip_unsupported => Ok(None),
                Err(error) => Err(error),
            }
        })?
        .into_iter();
    Ok(trees
        .iter()
        .map(|tree| Obtained(obtained.by_ref().take(tree.generations.len()).collect()))
        .collect())
}

/// Write `tree` into `into` from what its actions wrote ([`obtain_all`]): the
/// files it keeps where its manifest places them, then its indexes, then its
/// format passes.
pub fn place(
    generator: &Generator,
    store: &dyn ContentStore,
    tree: &ExpandedTree,
    Obtained(mut obtained): Obtained,
    into: &Path,
) -> Result<Report, MaterializeError> {
    let name = || tree.name.clone();
    let mut report = Report::default();
    let mut placed: BTreeMap<String, (Digest, String)> = BTreeMap::new();
    for (placed_generation, obtained) in tree.generations.iter().zip(&mut obtained) {
        let shown = placed_generation.generation.arguments.join(" ");
        let Some((produced, contents)) = obtained else {
            report.runs += 1;
            report.declined.push(shown);
            continue;
        };
        match produced.provenance {
            Provenance::Hit => report.hits += 1,
            Provenance::Ran => report.runs += 1,
        }
        report.reads.extend(produced.reads.iter().cloned());
        report.absent.extend(produced.absent.iter().cloned());
        record_inputs(&mut report.inputs, &produced.inputs)
            .map_err(|path| MaterializeError::InputMoved { tree: name(), path })?;
        report.actions.push(ActionRecord {
            kind: ActionKind::Generation {
                arguments: placed_generation.generation.arguments.clone(),
            },
            key: produced.key.clone(),
            input_root: produced.input_root.clone(),
            output_root: root_of(
                produced
                    .files
                    .iter()
                    .map(|(path, file)| (path, &file.digest, file.is_executable)),
            )
            .map_err(|detail| MaterializeError::Invalid {
                tree: name(),
                detail,
            })?,
        });
        for (relative, file) in &produced.files {
            let Some(bytes) = contents.remove(relative) else {
                continue;
            };
            // A generation that writes at the paths its files have under the
            // root (`generate-w3c` into an output root) is placed at the root.
            let path = match placed_generation.place.as_str() {
                "" | "." => relative.clone(),
                place => format!("{place}/{relative}"),
            };
            if let Some((digest, first)) = placed.get(&path) {
                if *digest != file.digest {
                    return Err(MaterializeError::Collision {
                        tree: name(),
                        path,
                        first: first.clone(),
                        second: shown,
                    });
                }
                continue;
            }
            write_file(&into.join(&path), &bytes, file.is_executable)?;
            placed.insert(path.clone(), (file.digest.clone(), shown.clone()));
            report.files.insert(path);
        }
    }

    for index in &tree.indexes {
        let dirs = matching(into, &index.directories, Kind::Directory).map_err(|detail| {
            MaterializeError::Invalid {
                tree: name(),
                detail,
            }
        })?;
        for dir in dirs.iter().filter(|d| !index.except.contains(d)) {
            // The modules this materialization placed in the directory, in
            // byte order: a file left there by an older copy of the tree is
            // no module of it, and is removed after (`remove_unproduced`).
            let names: Vec<String> = placed_in(&report.files, dir)
                .filter(|name| *name != index.file)
                .map(str::to_string)
                .collect();
            if names.is_empty() {
                continue;
            }
            let mut text = index.header.clone();
            for entry in &index.entries {
                for name in names.iter().filter(|n| wildcard(&entry.files, n)) {
                    text.push_str(&entry.line.replace("{module}", super::tree::stem(name)));
                }
            }
            // `{dir}` places the index beside its directory rather than in it
            // (Rust's `generated.rs` for `generated/`).
            let path = if index.file.contains("{dir}") {
                index.file.replace("{dir}", dir)
            } else {
                format!("{dir}/{}", index.file)
            };
            write_file(&into.join(&path), text.as_bytes(), false)?;
            report.files.insert(path);
        }
    }

    // A generation that read a file of the tree read what the checkout held of
    // it before, and one that looked for it and did not find it finds it the
    // next time.
    for (placed_generation, obtained) in tree.generations.iter().zip(&obtained) {
        let Some((produced, _)) = obtained else {
            continue;
        };
        let mut looked_for = produced.reads.iter().chain(&produced.absent);
        if let Some(path) = looked_for.find(|path| report.files.contains(*path)) {
            return Err(MaterializeError::ReadsItself {
                tree: name(),
                arguments: placed_generation.generation.arguments.join(" "),
                path: path.clone(),
                writer: match placed.get(path) {
                    Some((_, by)) => format!("by `{by}`"),
                    None => "as the index of a directory".to_string(),
                },
            });
        }
    }

    let formatter = Formatter::new(generator.root());
    for format in &tree.formats {
        for pattern in &format.directories {
            let dirs = matching(into, pattern, Kind::Directory).map_err(|detail| {
                MaterializeError::Invalid {
                    tree: name(),
                    detail,
                }
            })?;
            for dir in dirs {
                let (tool, pass) = match format.tool {
                    FormatTool::Rustfmt => (
                        "rustfmt",
                        formatter
                            .rustfmt(store, &into.join(&dir))
                            .map_err(|e| e.in_tree(&tree.name, &dir))?,
                    ),
                };
                let Some(pass) = pass else {
                    continue;
                };
                match pass.provenance {
                    Provenance::Hit => report.hits += 1,
                    Provenance::Ran => report.runs += 1,
                }
                report.actions.push(ActionRecord {
                    kind: ActionKind::Format {
                        tool,
                        directory: dir,
                    },
                    key: pass.key,
                    input_root: pass.input_root,
                    output_root: pass.output_root,
                });
            }
        }
    }
    Ok(report)
}

/// The bytes of the files a tree keeps of one action, by their path in its
/// output.
type Contents = BTreeMap<String, Vec<u8>>;

/// The action of `placed`, from its recorded result or from a run, and the
/// bytes of the files the tree keeps of it.
///
/// A store says it holds a blob by the blob's length and judges its bytes when
/// they are read. A recorded result whose blob turns out not to be the one it
/// names (a crash of the machine tore it) is a result whose outputs are
/// missing, which is a miss, so the action is produced again. A run's own
/// blobs were stored a moment ago: one of those that is not there is a defect
/// of the store.
fn obtain(
    generator: &Generator,
    store: &dyn ContentStore,
    tree: &str,
    placed: &PlacedGeneration,
) -> Result<(Produced, Contents), MaterializeError> {
    let produce = || {
        let produced = generator
            .produce(store, &placed.generation)
            .map_err(|source| MaterializeError::Generation {
                tree: tree.to_string(),
                source,
            })?;
        let contents = contents_of(store, &produced, &placed.keep)?;
        Ok::<_, MaterializeError>((produced, contents))
    };
    let mut obtained = produce()?;
    if matches!(
        (&obtained.0.provenance, &obtained.1),
        (Provenance::Hit, Err(_))
    ) {
        obtained = produce()?;
    }
    match obtained {
        (produced, Ok(contents)) => Ok((produced, contents)),
        (_, Err(digest)) => Err(MaterializeError::Lost {
            tree: tree.to_string(),
            digest,
        }),
    }
}

/// The bytes of the files of `produced` that `keep` keeps, or the first
/// digest among them `store` does not hold.
fn contents_of(
    store: &dyn ContentStore,
    produced: &Produced,
    keep: &[String],
) -> io::Result<Result<Contents, Digest>> {
    let mut contents = Contents::new();
    for (relative, file) in &produced.files {
        if !kept(keep, relative) {
            continue;
        }
        let Some(bytes) = store.read_blob(&file.digest)? else {
            return Ok(Err(file.digest.clone()));
        };
        contents.insert(relative.clone(), bytes);
    }
    Ok(Ok(contents))
}

/// The names of the files of `placed` (paths relative to the directory a tree
/// is materialized into) that are directly in `dir`, in the set's order.
fn placed_in<'a>(placed: &'a BTreeSet<String>, dir: &'a str) -> impl Iterator<Item = &'a str> {
    placed.iter().filter_map(move |file| {
        file.strip_prefix(dir)?
            .strip_prefix('/')
            .filter(|name| !name.contains('/'))
    })
}

impl PlacedGeneration {
    /// Whether the tree keeps the file a run wrote at `relative` in its output.
    /// What it does not keep it reads nothing of: no other file is placed or
    /// compared.
    pub fn keeps(&self, relative: &str) -> bool {
        kept(&self.keep, relative)
    }
}

/// Whether a file at `relative` in a generation's output is one the tree
/// keeps: every file when `keep` is empty, else one some pattern matches
/// component by component.
fn kept(keep: &[String], relative: &str) -> bool {
    keep.is_empty()
        || keep
            .iter()
            .any(|pattern| matches_components(pattern, relative))
}

fn write_file(path: &Path, bytes: &[u8], is_executable: bool) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = if is_executable { 0o755 } else { 0o644 };
        fs::set_permissions(path, fs::Permissions::from_mode(mode))?;
    }
    #[cfg(not(unix))]
    let _ = is_executable;
    Ok(())
}

/// Why a format pass did not run.
#[derive(Debug)]
enum FormatError {
    Io(io::Error),
    Tool { tool: &'static str, stderr: String },
}

impl From<io::Error> for FormatError {
    fn from(e: io::Error) -> Self {
        FormatError::Io(e)
    }
}

impl FormatError {
    fn in_tree(self, tree: &str, dir: &str) -> MaterializeError {
        match self {
            FormatError::Io(e) => MaterializeError::Io(e),
            FormatError::Tool { tool, stderr } => MaterializeError::Format {
                tree: tree.to_string(),
                tool,
                dir: dir.to_string(),
                stderr,
            },
        }
    }
}

/// A format pass that had files to format: where its result came from, its
/// key, and the roots of what it read and wrote.
struct FormatPass {
    provenance: Provenance,
    key: Digest,
    input_root: Digest,
    output_root: Digest,
}

/// The formatters of the checkout, each named by its version and settings.
struct Formatter {
    root: PathBuf,
    rustfmt: OnceCell<Result<(String, String), String>>,
}

impl Formatter {
    fn new(root: &Path) -> Formatter {
        Formatter {
            root: root.to_path_buf(),
            rustfmt: OnceCell::new(),
        }
    }

    /// `rustfmt --version` and the workspace's edition, the two things besides
    /// a file's bytes that decide what rustfmt makes of it (the repository
    /// holds no rustfmt configuration).
    fn rustfmt_settings(&self) -> Result<&(String, String), FormatError> {
        self.rustfmt
            .get_or_init(|| {
                let output = Process::new("rustfmt")
                    .arg("--version")
                    .output()
                    .map_err(|e| format!("rustfmt --version: {e}"))?;
                if !output.status.success() {
                    return Err(format!(
                        "rustfmt --version: {}",
                        String::from_utf8_lossy(&output.stderr).trim()
                    ));
                }
                let version = String::from_utf8_lossy(&output.stdout).trim().to_string();
                let manifest = fs::read_to_string(self.root.join("Cargo.toml"))
                    .map_err(|e| format!("Cargo.toml: {e}"))?;
                let edition = manifest
                    .parse::<toml::Table>()
                    .ok()
                    .and_then(|t| {
                        t.get("workspace")?
                            .get("package")?
                            .get("edition")?
                            .as_str()
                            .map(str::to_string)
                    })
                    .ok_or_else(|| "Cargo.toml declares no workspace edition".to_string())?;
                Ok((version, edition))
            })
            .as_ref()
            .map_err(|stderr| FormatError::Tool {
                tool: "rustfmt",
                stderr: stderr.clone(),
            })
    }

    /// Format the `.rs` files directly in `dir` as rustfmt does, from `store`
    /// when it holds the result. `None` when the directory holds none.
    ///
    /// rustfmt formats a file and every module file it declares out of line,
    /// at any depth (a `mod.rs` naming `test144` reaches `test144/*.rs`). So
    /// the action's inputs and outputs are every `.rs` under `dir`, and the
    /// files it is handed are those directly in it.
    fn rustfmt(
        &self,
        store: &dyn ContentStore,
        dir: &Path,
    ) -> Result<Option<FormatPass>, FormatError> {
        let (version, edition) = self.rustfmt_settings()?.clone();
        let all = rust_files_under(dir)?;
        let names: Vec<String> = all.iter().filter(|p| !p.contains('/')).cloned().collect();
        if names.is_empty() {
            return Ok(None);
        }
        let mut files = BTreeMap::new();
        for path in &all {
            files.insert(
                path.clone(),
                InputFile {
                    digest: Digest::of(&fs::read(dir.join(path))?),
                    is_executable: false,
                },
            );
        }
        let root = input_root(&files).map_err(|e| FormatError::Tool {
            tool: "rustfmt",
            stderr: e.to_string(),
        })?;
        let mut arguments = vec![
            "rustfmt".to_string(),
            "--edition".to_string(),
            edition,
            "--quiet".to_string(),
        ];
        arguments.extend(names.iter().cloned());
        let properties = vec![Property {
            name: "sce.formatter.rustfmt".to_string(),
            value: version,
        }];
        let command = Command {
            arguments: arguments.clone(),
            environment_variables: Vec::new(),
            platform: Some(platform(properties.clone())),
            working_directory: String::new(),
            output_paths: all.clone(),
        };
        let (command_digest, command_bytes) = Digest::of_message(&command);
        let key = Digest::of_message(&Action {
            command_digest: Some(command_digest),
            input_root_digest: Some(root.digest.clone()),
            do_not_cache: false,
            salt: Vec::new(),
            platform: Some(platform(properties)),
        })
        .0;

        if let Some(result) = store.action_result(&key)? {
            let mut formatted = Vec::new();
            for output in &result.output_files {
                let Some(digest) = &output.digest else {
                    formatted.clear();
                    break;
                };
                match store.read_blob(digest)? {
                    Some(bytes) => formatted.push((output.path.clone(), bytes)),
                    None => {
                        formatted.clear();
                        break;
                    }
                }
            }
            let complete = formatted.len() == all.len()
                && formatted.iter().all(|(path, _)| all.contains(path));
            if complete {
                let mut written = Vec::new();
                for (path, bytes) in formatted {
                    write_file(&dir.join(&path), &bytes, false)?;
                    written.push((path, Digest::of(&bytes)));
                }
                return Ok(Some(FormatPass {
                    provenance: Provenance::Hit,
                    output_root: format_output_root(&written)?,
                    key,
                    input_root: root.digest,
                }));
            }
        }

        let output = Process::new("rustfmt")
            .args(&arguments[1..])
            .current_dir(dir)
            .output()?;
        if !output.status.success() {
            return Err(FormatError::Tool {
                tool: "rustfmt",
                stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            });
        }
        let mut output_files = Vec::new();
        let mut written = Vec::new();
        for path in &all {
            let digest = store.write_blob(&fs::read(dir.join(path))?)?;
            written.push((path.clone(), digest.clone()));
            output_files.push(OutputFile {
                path: path.clone(),
                digest: Some(digest),
                is_executable: false,
            });
        }
        store.write_blob(&command_bytes)?;
        for (_, bytes) in &root.directories {
            store.write_blob(bytes)?;
        }
        store.record_action_result(
            &key,
            &ActionResult {
                output_files,
                ..ActionResult::default()
            },
        )?;
        Ok(Some(FormatPass {
            provenance: Provenance::Ran,
            output_root: format_output_root(&written)?,
            key,
            input_root: root.digest,
        }))
    }
}

/// The Merkle root of the files a format pass wrote, none executable.
fn format_output_root(written: &[(String, Digest)]) -> Result<Digest, FormatError> {
    root_of(written.iter().map(|(path, digest)| (path, digest, false))).map_err(|stderr| {
        FormatError::Tool {
            tool: "rustfmt",
            stderr,
        }
    })
}

/// Remove from `into` every generated file under `tree`'s roots that
/// `report`'s materialization did not write, and every directory that leaves
/// empty: what a tree materialized over an older copy of itself (the
/// checkout, while the tree is committed) needs to be that tree and nothing
/// more. A file written by hand beside the generated ones is not the tree's
/// ([`is_generated_file`]) and stays. Returns the files removed, relative to
/// `into`.
pub fn remove_unproduced(
    tree: &ExpandedTree,
    into: &Path,
    report: &Report,
) -> Result<Vec<String>, MaterializeError> {
    let invalid = |detail: String| MaterializeError::Invalid {
        tree: tree.name.clone(),
        detail,
    };
    let mut removed = Vec::new();
    for pattern in &tree.roots {
        for dir in matching(into, pattern, Kind::Directory).map_err(invalid)? {
            if tree.excepts(&dir) {
                continue;
            }
            for file in files_under(into, &dir)? {
                if !report.files.contains(&file) && is_generated_file(&into.join(&file))? {
                    fs::remove_file(into.join(&file))?;
                    removed.push(file);
                }
            }
            remove_empty_directories(&into.join(&dir))?;
        }
    }
    Ok(removed)
}

/// Remove every empty directory under `dir`, and `dir` itself when that
/// leaves it empty.
fn remove_empty_directories(dir: &Path) -> io::Result<()> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            remove_empty_directories(&entry.path())?;
        }
    }
    if fs::read_dir(dir)?.next().is_none() {
        fs::remove_dir(dir)?;
    }
    Ok(())
}

/// How a materialized tree differs from a committed one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Difference {
    /// A generated file committed under a root of the tree that the actions
    /// did not write.
    NotProduced(String),
    /// A file the actions wrote that is not committed.
    NotCommitted(String),
    /// A file both hold, with different bytes.
    Differs(String),
}

impl std::fmt::Display for Difference {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Difference::NotProduced(p) => write!(f, "committed, not produced: {p}"),
            Difference::NotCommitted(p) => write!(f, "produced, not committed: {p}"),
            Difference::Differs(p) => write!(f, "different bytes:          {p}"),
        }
    }
}

/// How the tree materialized into `into` differs from the one committed in the
/// checkout at `root`, over the tree's roots. A committed file counts when it
/// is generated ([`is_generated_file`]); the files written by hand beside a
/// generated tree are not the tree's.
pub fn compare(
    tree: &ExpandedTree,
    root: &Path,
    into: &Path,
) -> Result<Vec<Difference>, MaterializeError> {
    let invalid = |detail: String| MaterializeError::Invalid {
        tree: tree.name.clone(),
        detail,
    };
    let mut committed = BTreeSet::new();
    let mut produced = BTreeSet::new();
    let owned = |dir: &String| !tree.excepts(dir);
    for pattern in &tree.roots {
        for dir in matching(root, pattern, Kind::Directory)
            .map_err(invalid)?
            .iter()
            .filter(|d| owned(d))
        {
            for file in files_under(root, dir)? {
                if is_generated_file(&root.join(&file))? {
                    committed.insert(file);
                }
            }
        }
        for dir in matching(into, pattern, Kind::Directory)
            .map_err(invalid)?
            .iter()
            .filter(|d| owned(d))
        {
            produced.extend(files_under(into, dir)?);
        }
    }
    let mut differences = Vec::new();
    for file in committed.union(&produced) {
        match (committed.contains(file), produced.contains(file)) {
            (true, false) => differences.push(Difference::NotProduced(file.clone())),
            (false, true) => {
                // A file written by hand that the tree's actions also write is
                // still the actions' file: compare it.
                if root.join(file).is_file() {
                    if fs::read(root.join(file))? != fs::read(into.join(file))? {
                        differences.push(Difference::Differs(file.clone()));
                    }
                } else {
                    differences.push(Difference::NotCommitted(file.clone()));
                }
            }
            (true, true) => {
                if fs::read(root.join(file))? != fs::read(into.join(file))? {
                    differences.push(Difference::Differs(file.clone()));
                }
            }
            (false, false) => unreachable!("a member of the union is in one of the sets"),
        }
    }
    Ok(differences)
}

/// Every file under `dir` (relative to `base`), relative to `base`, sorted.
fn files_under(base: &Path, dir: &str) -> io::Result<Vec<String>> {
    let mut found = Vec::new();
    let mut pending = vec![dir.to_string()];
    while let Some(current) = pending.pop() {
        for entry in fs::read_dir(base.join(&current))? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = format!("{current}/{name}");
            let kind = entry.file_type()?;
            if kind.is_dir() {
                pending.push(path);
            } else if kind.is_file() {
                found.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Every `.rs` file under `dir`, by its path relative to `dir` with `/`
/// between components, sorted.
fn rust_files_under(dir: &Path) -> io::Result<Vec<String>> {
    let mut found = Vec::new();
    let mut pending = vec![String::new()];
    while let Some(current) = pending.pop() {
        for entry in fs::read_dir(dir.join(&current))? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = if current.is_empty() {
                name.clone()
            } else {
                format!("{current}/{name}")
            };
            let kind = entry.file_type()?;
            if kind.is_dir() {
                pending.push(path);
            } else if kind.is_file() && name.ends_with(".rs") {
                found.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Whether the file at `path` is generator output, by what it says of itself
/// (the rules of `sce_generated_file` in scripts/lib/sce_generated_tree.sh):
/// the drift header's banner or `GENERATED -- DO NOT EDIT` on its first line,
/// a sourcemap holding `"source_hash"`, a machine's name table that names its
/// format (docs/adr/0244), or the stub document of a hybrid invoke's child.
pub fn is_generated_file(path: &Path) -> io::Result<bool> {
    let bytes = fs::read(path)?;
    let text = String::from_utf8_lossy(&bytes);
    let first = text.lines().next().unwrap_or("");
    if (first.contains("SCE-GENERATED ") && first.contains("DO NOT EDIT"))
        || first.contains("GENERATED -- DO NOT EDIT")
    {
        return Ok(true);
    }
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    if name == "sce_sourcemap.json" {
        return Ok(text.contains("\"source_hash\""));
    }
    if name.ends_with(crate::name_table::FILE_SUFFIX) {
        return Ok(text.contains(&format!("\"format\": \"{}\"", crate::name_table::FORMAT)));
    }
    if let Some(stem) = name.strip_suffix(".scxml") {
        // The stub as the generator writes it, compared as the shell rule reads
        // a file (`$(<file)`), with its trailing newlines left off.
        let stub = crate::model::HybridInvokeInfo::stub_document_named(stem);
        return Ok(text.trim_end_matches('\n') == stub.trim_end_matches('\n'));
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two generations that read one file read the same bytes, or the tree
    /// is refused: its provenance could name only one of them.
    #[test]
    fn a_file_two_generations_read_with_different_bytes_is_named() {
        let mut held = BTreeMap::new();
        let first: BTreeMap<String, Digest> = [
            ("t/a.jinja2".to_string(), Digest::of(b"a")),
            ("x/doc.scxml".to_string(), Digest::of(b"doc")),
        ]
        .into_iter()
        .collect();
        record_inputs(&mut held, &first).unwrap();
        let same: BTreeMap<String, Digest> = [("t/a.jinja2".to_string(), Digest::of(b"a"))]
            .into_iter()
            .collect();
        record_inputs(&mut held, &same).unwrap();
        assert_eq!(held, first);
        let moved: BTreeMap<String, Digest> = [("x/doc.scxml".to_string(), Digest::of(b"doc!"))]
            .into_iter()
            .collect();
        assert_eq!(
            record_inputs(&mut held, &moved),
            Err("x/doc.scxml".to_string())
        );
        assert_eq!(held, first, "the moved digest replaced the first");
    }

    /// An action's output root is the REAPI Merkle root of its files: the
    /// same files give one root whatever their order, and a changed byte or
    /// executable bit another.
    #[test]
    fn an_output_root_is_the_merkle_root_of_the_files() {
        let a = "gen/a.rs".to_string();
        let b = "b.rs".to_string();
        let (da, db) = (Digest::of(b"a"), Digest::of(b"b"));
        let one = root_of([(&a, &da, false), (&b, &db, false)]).unwrap();
        let other_order = root_of([(&b, &db, false), (&a, &da, false)]).unwrap();
        assert_eq!(one, other_order);
        let expected = input_root(
            &[
                (
                    a.clone(),
                    InputFile {
                        digest: da.clone(),
                        is_executable: false,
                    },
                ),
                (
                    b.clone(),
                    InputFile {
                        digest: db.clone(),
                        is_executable: false,
                    },
                ),
            ]
            .into_iter()
            .collect(),
        )
        .unwrap()
        .digest;
        assert_eq!(one, expected);
        let edited = Digest::of(b"a!");
        assert_ne!(
            one,
            root_of([(&a, &edited, false), (&b, &db, false)]).unwrap()
        );
        assert_ne!(one, root_of([(&a, &da, true), (&b, &db, false)]).unwrap());
    }

    #[test]
    fn a_keep_pattern_matches_component_by_component() {
        assert!(kept(&[], "any/thing.rs"));
        let keep = vec!["*.rs".to_string()];
        assert!(kept(&keep, "a_sm.rs"));
        assert!(
            !kept(&keep, "sub/a_sm.rs"),
            "a top-level pattern kept a nested file"
        );
        assert!(!kept(&keep, "sce_sourcemap.json"));
        let nested = vec!["*/*.go".to_string()];
        assert!(kept(&nested, "fn/a.go"));
    }

    /// An index names the files placed directly in its directory and no
    /// other: not a file of a directory below, nor of a directory whose name
    /// the indexed one begins.
    #[test]
    fn an_index_names_only_what_was_placed_directly_in_its_directory() {
        let placed: BTreeSet<String> = [
            "gen/a_sm.rs",
            "gen/b.rs",
            "gen/deeper/c_sm.rs",
            "generated/d.rs",
            "other/e.rs",
        ]
        .iter()
        .map(|p| p.to_string())
        .collect();
        let names: Vec<&str> = placed_in(&placed, "gen").collect();
        assert_eq!(names, ["a_sm.rs", "b.rs"]);
        assert_eq!(placed_in(&placed, "missing").count(), 0);
    }

    /// A stand-in generator, called as a run calls the generator
    /// (`--reads <file> probe <out>`): it reads nothing and writes the nine
    /// bytes `generated` into `<out>/a.txt`.
    #[cfg(unix)]
    const WRITES_ONE_FILE: &str = "#!/bin/sh\n\
        : > \"$2\" || exit 1\n\
        printf generated > \"$4/a.txt\"\n";

    /// `program`, a shell script, as the generator of an empty checkout. `dir`
    /// holds the program and the checkout, which is `dir/checkout`.
    #[cfg(unix)]
    fn a_generator(dir: &Path, program: &str) -> Generator {
        use crate::action::identity::{GeneratorIdentity, RunTime};

        let binary = dir.join("sce-codegen");
        crate::test_executable::install_executable(&binary, program)
            .expect("install the stand-in generator");
        let checkout = dir.join("checkout");
        fs::create_dir(&checkout).expect("a checkout");
        let identity = GeneratorIdentity {
            source_digest: "s".into(),
            run_time: RunTime::InInputRoot,
            rustc: "r".into(),
            os_family: "linux".into(),
        };
        Generator::new(&checkout, &binary, "s", identity).expect("the generator")
    }

    /// A tree of one generation for each of `arguments`, all placed in `gen`,
    /// a member that is declined skipped.
    #[cfg(unix)]
    fn a_tree_of(name: &str, arguments: &[&[&str]]) -> ExpandedTree {
        use crate::action::generation::Generation;

        ExpandedTree {
            name: name.into(),
            roots: vec!["gen".into()],
            except: Vec::new(),
            committed: false,
            generations: arguments
                .iter()
                .map(|arguments| PlacedGeneration {
                    generation: Generation {
                        arguments: arguments.iter().map(|a| a.to_string()).collect(),
                        environment: BTreeMap::new(),
                    },
                    place: "gen".into(),
                    keep: Vec::new(),
                    skip_unsupported: true,
                })
                .collect(),
            indexes: Vec::new(),
            formats: Vec::new(),
            listed: BTreeSet::new(),
        }
    }

    /// [`WRITES_ONE_FILE`] as the generator of an empty checkout, and a tree
    /// of its one generation.
    #[cfg(unix)]
    fn a_tree_of_one_file(dir: &Path) -> (Generator, ExpandedTree) {
        (
            a_generator(dir, WRITES_ONE_FILE),
            a_tree_of("one-file", &[&["probe", "{out}"]]),
        )
    }

    /// `count` generations at a time.
    #[cfg(unix)]
    fn at_once(count: usize) -> Jobs {
        Jobs::count(std::num::NonZeroUsize::new(count).expect("a count of jobs"))
    }

    /// A recorded result whose blob a crash of the machine tore is a miss: the
    /// action runs again, the tree gets the bytes the action writes, and the
    /// materialization after it hits. That holds of a blob torn to its own
    /// length too, which the store takes for the blob until it is read.
    #[cfg(unix)]
    #[test]
    fn a_result_whose_blob_is_torn_is_produced_again() {
        for torn in [&b""[..], &b"gene"[..], &[0u8; 9][..]] {
            let dir = tempfile::tempdir().unwrap();
            let (generator, tree) = a_tree_of_one_file(dir.path());
            let store = crate::action::store::LocalStore::at(dir.path().join("cache"));
            let materialized = |into: &str| {
                let into = dir.path().join(into);
                let report = materialize(&generator, &store, &at_once(1), &tree, &into)
                    .unwrap_or_else(|e| panic!("torn to {torn:?}: {e}"));
                assert_eq!(fs::read(into.join("gen/a.txt")).unwrap(), b"generated");
                (report.hits, report.runs)
            };
            assert_eq!(materialized("first"), (0, 1));
            let hash = Digest::of(b"generated").hash;
            let blob = store.root().join("cas").join(&hash[..2]).join(&hash);
            assert_eq!(fs::read(&blob).unwrap(), b"generated");
            fs::write(&blob, torn).unwrap();
            assert_eq!(materialized("second"), (0, 1), "torn to {torn:?}");
            assert_eq!(materialized("third"), (1, 0), "torn to {torn:?}");
        }
    }

    /// A store that says it holds a blob and never gives it.
    #[cfg(unix)]
    struct Forgetful {
        store: crate::action::store::LocalStore,
        forgotten: Digest,
    }

    #[cfg(unix)]
    impl ContentStore for Forgetful {
        fn find_missing(&self, digests: &[Digest]) -> io::Result<Vec<Digest>> {
            self.store.find_missing(digests)
        }
        fn read_blob(&self, digest: &Digest) -> io::Result<Option<Vec<u8>>> {
            if *digest == self.forgotten {
                return Ok(None);
            }
            self.store.read_blob(digest)
        }
        fn write_blob(&self, bytes: &[u8]) -> io::Result<Digest> {
            self.store.write_blob(bytes)
        }
        fn action_result(&self, action: &Digest) -> io::Result<Option<ActionResult>> {
            self.store.action_result(action)
        }
        fn record_action_result(&self, action: &Digest, result: &ActionResult) -> io::Result<()> {
            self.store.record_action_result(action, result)
        }
    }

    /// A blob that a store never gives ends the materialization by its digest,
    /// whether the action ran for it or its result was recorded: producing it
    /// once more is the whole of what a materialization tries.
    #[cfg(unix)]
    #[test]
    fn a_blob_the_store_never_gives_is_named() {
        let dir = tempfile::tempdir().unwrap();
        let (generator, tree) = a_tree_of_one_file(dir.path());
        let store = Forgetful {
            store: crate::action::store::LocalStore::at(dir.path().join("cache")),
            forgotten: Digest::of(b"generated"),
        };
        for into in ["ran", "recorded"] {
            let into_dir = dir.path().join(into);
            match materialize(&generator, &store, &at_once(1), &tree, &into_dir) {
                Err(MaterializeError::Lost { tree, digest }) => {
                    assert_eq!(
                        (tree.as_str(), digest),
                        ("one-file", store.forgotten.clone())
                    );
                }
                other => panic!("{into}: the lost blob was not named: {other:?}"),
            }
        }
    }

    /// A stand-in generator that does what the name it is given says
    /// (`--reads <file> probe <name> <out>`): `late` in a name takes it a while,
    /// a `refused` one it refuses, a `declined` one it declines by the status
    /// a backend declines a document with, and for `reads-the-tree`,
    /// `looks-for-the-tree` and `looks-for-the-index` it says it read, or did
    /// not find, the checkout's `gen/a.txt` or its `gen/index.txt`. Of any
    /// other name it writes the name into `<out>/<name>.txt`.
    #[cfg(unix)]
    const DOES_WHAT_ITS_NAME_SAYS: &str = "#!/bin/sh\n\
        : > \"$2\" || exit 1\n\
        case \"$4\" in *late*) sleep 0.3 ;; esac\n\
        case \"$4\" in\n\
        *refused*) echo \"$4 is refused\" >&2; exit 3 ;;\n\
        *declined*) exit 7 ;;\n\
        reads-the-tree) echo \"$PWD/gen/a.txt\" > \"$2\" ;;\n\
        looks-for-the-tree) echo \"?$PWD/gen/a.txt\" > \"$2\" ;;\n\
        looks-for-the-index) echo \"?$PWD/gen/index.txt\" > \"$2\" ;;\n\
        esac\n\
        printf %s \"$4\" > \"$5/$4.txt\"\n";

    /// A stand-in generator called as [`DOES_WHAT_ITS_NAME_SAYS`] is, whose run
    /// of `waits` ends after one of `b` has begun, or is refused where none
    /// begins.
    #[cfg(unix)]
    const WAITS_FOR_THE_OTHER_TREE: &str = "#!/bin/sh\n\
        : > \"$2\" || exit 1\n\
        case \"$4\" in\n\
        b) : > \"${0%/*}/b-began\" ;;\n\
        waits)\n\
        tries=0\n\
        until [ -e \"${0%/*}/b-began\" ]; do\n\
        tries=$((tries + 1))\n\
        if [ \"$tries\" -gt 600 ]; then echo \"b did not begin beside it\" >&2; exit 3; fi\n\
        sleep 0.1\n\
        done ;;\n\
        esac\n\
        printf %s \"$4\" > \"$5/$4.txt\"\n";

    /// A tree and what is said of it are the same however many of its actions
    /// run at once, the one that ends last first in the manifest here, and the
    /// actions that ran beside one another are answered by the cache after.
    #[cfg(unix)]
    #[test]
    fn a_tree_is_the_same_however_many_of_its_actions_run_at_once() {
        let dir = tempfile::tempdir().unwrap();
        let generator = a_generator(dir.path(), DOES_WHAT_ITS_NAME_SAYS);
        let tree = a_tree_of(
            "names",
            &[
                &["probe", "late-a", "{out}"],
                &["probe", "b", "{out}"],
                &["probe", "late-declined", "{out}"],
                &["probe", "c", "{out}"],
            ],
        );
        let made = |cache: &str, count: usize, into: &str| {
            let store = crate::action::store::LocalStore::at(dir.path().join(cache));
            let into = dir.path().join(into);
            let report = materialize(&generator, &store, &at_once(count), &tree, &into).unwrap();
            for name in ["late-a", "b", "c"] {
                let file = into.join(format!("gen/{name}.txt"));
                assert_eq!(fs::read_to_string(file).unwrap(), name);
            }
            report
        };
        let one = made("cache-1", 1, "one");
        assert_eq!((one.hits, one.runs, one.files.len()), (0, 4, 3));
        assert_eq!(one.declined, ["probe late-declined {out}"]);
        let four = made("cache-4", 4, "four");
        assert_eq!(four, one);
        let again = made("cache-4", 4, "again");
        assert_eq!((again.hits, again.runs), (3, 1));
        assert_eq!(again.actions, one.actions);
    }

    /// The actions of several trees run beside one another, a tree of one long
    /// action with the next one's, and each tree is what it is alone.
    #[cfg(unix)]
    #[test]
    fn the_actions_of_several_trees_are_one_list() {
        let dir = tempfile::tempdir().unwrap();
        let generator = a_generator(dir.path(), WAITS_FOR_THE_OTHER_TREE);
        let store = crate::action::store::LocalStore::at(dir.path().join("cache"));
        let trees = [
            a_tree_of("long", &[&["probe", "waits", "{out}"]]),
            a_tree_of(
                "short",
                &[&["probe", "a", "{out}"], &["probe", "b", "{out}"]],
            ),
        ];
        let obtained = obtain_all(&generator, &store, &at_once(2), &trees).unwrap();
        let written: Vec<BTreeSet<String>> = trees
            .iter()
            .zip(obtained)
            .map(|(tree, obtained)| {
                let into = dir.path().join(&tree.name);
                place(&generator, &store, tree, obtained, &into)
                    .unwrap()
                    .files
            })
            .collect();
        let files = |names: &[&str]| -> BTreeSet<String> {
            names.iter().map(|name| format!("gen/{name}.txt")).collect()
        };
        assert_eq!(written, [files(&["waits"]), files(&["a", "b"])]);
    }

    /// The generation a tree is refused for is the first refused one of the
    /// manifest, by its own message, also when one after it was refused first.
    #[cfg(unix)]
    #[test]
    fn the_first_refused_generation_of_the_manifest_is_named() {
        let dir = tempfile::tempdir().unwrap();
        let generator = a_generator(dir.path(), DOES_WHAT_ITS_NAME_SAYS);
        let store = crate::action::store::LocalStore::at(dir.path().join("cache"));
        let tree = a_tree_of(
            "names",
            &[
                &["probe", "a", "{out}"],
                &["probe", "refused-late", "{out}"],
                &["probe", "refused-at-once", "{out}"],
                &["probe", "b", "{out}"],
            ],
        );
        let into = dir.path().join("into");
        for count in [1, 4] {
            let refused =
                materialize(&generator, &store, &at_once(count), &tree, &into).unwrap_err();
            assert_eq!(
                refused.to_string(),
                "tree `names`: `sce-codegen probe refused-late {out}` exited with status 3:\n\
                 refused-late is refused\n"
            );
            assert!(!into.exists(), "a refused tree was placed");
        }
    }

    /// A tree one of whose generations reads what the tree writes, or looks for
    /// it, is refused, by the generation, the file and what writes it: what it
    /// holds would depend on what the checkout held.
    #[cfg(unix)]
    #[test]
    fn a_generation_that_reads_its_own_tree_is_refused() {
        use crate::action::tree::IndexRule;

        for (reader, read, writer) in [
            ("reads-the-tree", "gen/a.txt", "by `probe a {out}`"),
            ("looks-for-the-tree", "gen/a.txt", "by `probe a {out}`"),
            (
                "looks-for-the-index",
                "gen/index.txt",
                "as the index of a directory",
            ),
        ] {
            let dir = tempfile::tempdir().unwrap();
            let generator = a_generator(dir.path(), DOES_WHAT_ITS_NAME_SAYS);
            if reader == "reads-the-tree" {
                fs::create_dir(generator.root().join("gen")).unwrap();
                fs::write(generator.root().join("gen/a.txt"), "a before").unwrap();
            }
            let store = crate::action::store::LocalStore::at(dir.path().join("cache"));
            let mut tree = a_tree_of(
                "names",
                &[&["probe", "a", "{out}"], &["probe", reader, "{out}"]],
            );
            tree.indexes.push(IndexRule {
                directories: "gen".into(),
                file: "index.txt".into(),
                except: Vec::new(),
                header: "the files of gen\n".into(),
                entries: Vec::new(),
            });
            let into = dir.path().join("into");
            let refused =
                materialize(&generator, &store, &at_once(1), &tree, &into).expect_err(reader);
            let message = refused.to_string();
            let named = format!(
                "tree `names`: `probe {reader} {{out}}` reads {read}, which the tree writes \
                 ({writer}), so what the tree holds"
            );
            assert!(message.starts_with(&named), "{message}");
        }
    }

    #[test]
    fn a_file_is_generated_by_what_it_says_of_itself() {
        let tmp = tempfile::tempdir().unwrap();
        let write = |name: &str, text: &str| {
            let path = tmp.path().join(name);
            fs::write(&path, text).unwrap();
            path
        };
        assert!(
            is_generated_file(&write("a.rs", "// SCE-GENERATED \u{2014} DO NOT EDIT\nx")).unwrap()
        );
        assert!(is_generated_file(&write("mod.rs", "// GENERATED -- DO NOT EDIT (x)\n")).unwrap());
        assert!(!is_generated_file(&write("harness.rs", "// hand-written\n")).unwrap());
        assert!(
            is_generated_file(&write("sce_sourcemap.json", "{\"source_hash\":\"x\"}")).unwrap()
        );
        assert!(!is_generated_file(&write("other.json", "{\"source_hash\":\"x\"}")).unwrap());
        let table = "{\n  \"format\": \"sce-name-table\",\n  \"v\": 1\n}\n";
        assert!(is_generated_file(&write("lamp.names.json", table)).unwrap());
        assert!(!is_generated_file(&write("lamp.names.json", "{\"v\": 1}")).unwrap());
        assert!(!is_generated_file(&write("lamp.json", table)).unwrap());
        // The stub as the generator writes it, ending in a newline, and as the
        // text reads with that newline left off: both are the generator's.
        let stub = "<?xml version=\"1.0\"?>\n<scxml xmlns=\"http://www.w3.org/2005/07/scxml\" \
                    name=\"t_hybrid0\" initial=\"final\" version=\"1.0\">\n  <final id=\"final\"/>\n</scxml>\n";
        assert!(is_generated_file(&write("t_hybrid0.scxml", stub)).unwrap());
        assert!(is_generated_file(&write("t_hybrid0.scxml", stub.trim_end())).unwrap());
        assert!(!is_generated_file(&write("other.scxml", stub)).unwrap());
        let edited = stub.replace("<final id=\"final\"/>", "<final id=\"done\"/>");
        assert!(!is_generated_file(&write("t_hybrid0.scxml", &edited)).unwrap());
    }
}
