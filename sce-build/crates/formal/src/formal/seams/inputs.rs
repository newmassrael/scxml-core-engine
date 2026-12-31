// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What the judge of seams reads of the tree at its root, unit by unit
//! (docs/adr/0238, D3): the files of one implementation ([`Account`]), and the
//! files a run of the judge's own reads recorded ([`recorded`]).
//!
//! An implementation's account is the one answer to what a judgement of it
//! reads. The list of units names it with its key, the discharge of the body is
//! kept under it, and the checkers are run in a directory that holds it and
//! nothing else ([`Account::stage`]), so a file the account lacks is not there for a
//! checker to read: the body that needs it does not build, and is refused.
//!
//! - The seam's document and what it imports are the files the generator's own
//!   record of its reads names (`crate::query`, docs/adr/0189).
//! - A Rust body is built by cargo, so its account is what cargo reads of the
//!   tree: every file of the body's package and of each package it takes by a
//!   path, the manifests above them, the workspace's lock and cargo's
//!   configuration, and each file a source names outside its package
//!   (`#[path]`, `include!`, `include_str!`, `include_bytes!`). The files of a package
//!   are those cargo takes where no repository says which they are: all under its
//!   directory but a nested package, a hidden directory and what a build wrote. A
//!   package of a registry is no file of the tree: the account names each the
//!   lock resolves for the body, with its checksum there ([`Account::packages`]).
//! - A C11 body's account is the body, the C files compiled with it, the seam's
//!   header, and every file of the body's directory and of each directory its
//!   headers are searched in.
//!
//! No repository is asked: the files are the ones at the root.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Component, Path, PathBuf};
use std::rc::Rc;
use std::sync::LazyLock;

use proc_macro2::{Delimiter, Group, Literal, TokenStream, TokenTree};
use regex::Regex;
use toml::{Table, Value};

use super::{Implementation, Lane, SEAM_KIND};
use crate::formal::units::Package;
use crate::query::{Read, Reads};

/// The manifest of a package or of a workspace, by its file's name.
const MANIFEST: &str = "Cargo.toml";
/// The lock of a workspace, by its file's name.
const LOCK: &str = "Cargo.lock";
/// The tables of a manifest that name packages a package is built from.
const DEPENDENCY_TABLES: &[&str] = &[
    "dependencies",
    "dev-dependencies",
    "dev_dependencies",
    "build-dependencies",
    "build_dependencies",
];
/// The names cargo reads its configuration under in each directory above the
/// one it runs in.
const CONFIGURATIONS: &[&str] = &[".cargo/config.toml", ".cargo/config"];
/// The name cargo's configuration gives the registry of crates.io.
const CRATES_IO: &str = "crates-io";
/// The directories of a package whose sources its library is not built from.
const NOT_OF_THE_LIBRARY: &[&str] = &["tests", "benches", "examples"];

/// The words of a glob a workspace names its members with, each with the
/// expression it is read as.
static GLOB: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\*\*|\*|\?|\[[^\]]*\]").expect("a valid expression"));

/// The bytes of one file, held once however many units read it.
pub type Bytes = Rc<Vec<u8>>;

/// `named` read from the directory `dir`, itself a path from the root: a path
/// from the root, its names joined by `/`. None for a path that leads out of the
/// root, or an absolute one.
pub fn joined(dir: &str, named: &str) -> Option<String> {
    let mut names: Vec<String> = Vec::new();
    for part in Path::new(dir)
        .components()
        .chain(Path::new(named).components())
    {
        match part {
            Component::Normal(name) => names.push(name.to_str()?.to_string()),
            Component::ParentDir => {
                names.pop()?;
            }
            Component::CurDir => {}
            Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(names.join("/"))
}

/// The file `name` of the directory `dir`, a path from the root.
fn beside(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_string()
    } else {
        format!("{dir}/{name}")
    }
}

/// The directory of the file or directory at `path`, a path from the root; None
/// for the root.
fn above(path: &str) -> Option<&str> {
    if path.is_empty() {
        return None;
    }
    Some(path.rfind('/').map_or("", |at| &path[..at]))
}

/// Whether the directory at `path`, named `name`, is what a build wrote or
/// another repository's checkout, neither of which is a source of the tree that
/// holds it: one tagged as a cache, cargo's target directory beside a manifest,
/// CMake's and Gradle's build directories, and a directory with a repository
/// of its own.
fn is_no_source(path: &Path, name: &str) -> bool {
    let beside = |file: &str| {
        path.parent()
            .is_some_and(|parent| parent.join(file).is_file())
    };
    path.join("CACHEDIR.TAG").is_file()
        || path.join("CMakeCache.txt").is_file()
        || path.join(".git").exists()
        || (name == "target" && beside(MANIFEST))
        || (name == "build" && (beside("build.gradle.kts") || beside("build.gradle")))
}

/// Every file under the directory `dir` of the tree at `root`, by its path from
/// the root, into `into`: no hidden directory's, no directory's [`is_no_source`]
/// names, and none of a directory `left_out` answers for. A directory reached by
/// a link is read under the name of the link, but one that holds the link
/// itself, which has no end; `held` is the directories the walk is in.
fn files_under(
    root: &Path,
    dir: &str,
    left_out: &dyn Fn(&Path) -> bool,
    held: &mut Vec<PathBuf>,
    into: &mut BTreeSet<String>,
) -> Result<(), String> {
    let at = root.join(dir);
    let unread = |e: std::io::Error| format!("the directory {dir} cannot be read: {e}");
    let place = at.canonicalize().map_err(unread)?;
    if held.contains(&place) {
        return Ok(());
    }
    held.push(place);
    for entry in std::fs::read_dir(&at).map_err(unread)? {
        let name = entry.map_err(unread)?.file_name();
        let name = name.to_str().ok_or_else(|| {
            format!(
                "the directory {dir} holds {}, whose name is no text",
                name.to_string_lossy()
            )
        })?;
        let path = at.join(name);
        let named = beside(dir, name);
        if path.is_file() {
            into.insert(named);
        } else if path.is_dir()
            && !name.starts_with('.')
            && !is_no_source(&path, name)
            && !left_out(&path)
        {
            files_under(root, &named, left_out, held, into)?;
        }
    }
    held.pop();
    Ok(())
}

/// Every file of the directory a C11 body's headers are searched in, which its
/// manifest names `dir` and which must hold one: a directory that holds none is no
/// directory of a tree that is its files alone.
fn searched(root: &Path, dir: &str) -> Result<BTreeSet<String>, String> {
    let named = inside(dir)?;
    if !root.join(&named).is_dir() {
        return Err(format!("{dir} of include: no such directory"));
    }
    let mut files = BTreeSet::new();
    files_under(root, &named, &|_| false, &mut Vec::new(), &mut files)?;
    if files.is_empty() {
        return Err(format!(
            "{dir} of include: holds no file, so no header is found there"
        ));
    }
    Ok(files)
}

/// Every seam document of the tree at `root`: each `.scxml` file of it whose start
/// tag names the seam kind, but in a hidden directory, in what a build wrote and
/// in another repository's checkout.
pub fn seam_documents(root: &Path) -> Result<BTreeSet<String>, String> {
    let mut files = BTreeSet::new();
    let linked = |path: &Path| path.is_symlink();
    files_under(root, "", &linked, &mut Vec::new(), &mut files)?;
    Ok(files
        .into_iter()
        .filter(|path| path.ends_with(".scxml"))
        .filter(|path| {
            crate::confine::read_to_string(&root.join(path))
                .is_ok_and(|text| SEAM_KIND.is_match(&text))
        })
        .collect())
}

/// The name a list gives the file at `path`: its path from `root`, or, for a file
/// that is not under it (a fragment on a directory a run searches), the path as
/// it was read.
pub fn name_of(root: &Path, path: &Path) -> String {
    let whole = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(path)
    };
    let whole = crate::confine::lexical(&whole);
    whole
        .strip_prefix(root)
        .ok()
        .and_then(|inside| joined("", inside.to_str()?))
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

/// The files `reads` records, by the name a list gives each ([`name_of`]), with
/// where each was read: every file whose bytes were read or that was looked for
/// and there. A document of the standard library is the generator's own, which
/// its digest holds, and no file of the tree.
pub fn recorded(root: &Path, reads: &Reads) -> BTreeMap<String, PathBuf> {
    reads
        .as_slice()
        .iter()
        .filter_map(|read| match read {
            Read::File {
                path,
                digest: Some(_),
            } => Some(path),
            Read::Exists { path, there: true } if path.is_file() => Some(path),
            _ => None,
        })
        .filter(|path| !crate::forge::stdlib::names_standard(path))
        .map(|path| (name_of(root, path), path.clone()))
        .collect()
}

/// The files of the tree `reads` records that `account` does not hold: what a
/// judgement read and its unit does not name.
pub fn undeclared(root: &Path, reads: &Reads, account: &Account) -> Vec<String> {
    recorded(root, reads)
        .into_keys()
        .filter(|name| !account.files.contains_key(name))
        .collect()
}

/// What a judgement of one implementation reads of the tree.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Account {
    /// Every file, by its path from the root.
    files: BTreeMap<String, Bytes>,
    /// The manifest of the workspace the body's package is built in, and its
    /// text as the copy holds it ([`Workspace::of_the_copy`]).
    workspace: Option<(String, String)>,
    /// The packages of a registry the body is built from.
    packages: Vec<Package>,
}

impl Account {
    /// The packages of a registry the body is built from, none of them a file of
    /// the tree: each the workspace's lock resolves for a package of the account,
    /// for whatever platform, in the order of their names. The lock is a file of
    /// the account, so its key holds each by its checksum.
    pub fn packages(&self) -> &[Package] {
        &self.packages
    }

    /// The files, each by its path from the root, in the order of the paths.
    pub fn files(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.files
            .iter()
            .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
    }

    /// Write the files into `into`, each at its path from the root, and nothing
    /// else.
    pub fn stage(&self, into: &Path) -> std::io::Result<()> {
        for (path, bytes) in &self.files {
            let staged = into.join(path);
            if let Some(dir) = staged.parent() {
                std::fs::create_dir_all(dir)?;
            }
            match &self.workspace {
                Some((manifest, text)) if manifest == path => std::fs::write(&staged, text)?,
                _ => std::fs::write(&staged, bytes.as_slice())?,
            }
        }
        Ok(())
    }
}

/// The tree at the root the judge is given, each file of it read once.
pub struct Tree<'a> {
    root: &'a Path,
    held: RefCell<BTreeMap<String, Option<Bytes>>>,
    /// What cargo reads to build the package at each directory asked for.
    built: RefCell<BTreeMap<String, Rc<Built>>>,
}

impl<'a> Tree<'a> {
    pub fn new(root: &'a Path) -> Self {
        Self {
            root,
            held: RefCell::new(BTreeMap::new()),
            built: RefCell::new(BTreeMap::new()),
        }
    }

    /// The file at `path`, a path from the root; None where none can be read.
    fn file(&self, path: &str) -> Option<Bytes> {
        if let Some(held) = self.held.borrow().get(path) {
            return held.clone();
        }
        let read = crate::confine::read(&self.root.join(path))
            .ok()
            .map(Rc::new);
        self.held
            .borrow_mut()
            .insert(path.to_string(), read.clone());
        read
    }

    /// The TOML file at `path`; None where there is none.
    fn table(&self, path: &str) -> Result<Option<Table>, String> {
        let Some(bytes) = self.file(path) else {
            return Ok(None);
        };
        std::str::from_utf8(&bytes)
            .map_err(|e| e.to_string())
            .and_then(|text| text.parse::<Table>().map_err(|e| e.message().to_string()))
            .map(Some)
            .map_err(|why| format!("{path} cannot be read: {why}"))
    }

    /// What a judgement of `implementation` reads, `documents` the names of the
    /// files its seam is read from; or why it cannot be said, a problem of the
    /// declaration.
    pub fn account(
        &self,
        implementation: &Implementation,
        documents: impl IntoIterator<Item = String>,
    ) -> Result<Account, String> {
        let mut names: BTreeSet<String> = documents.into_iter().collect();
        let mut workspace = None;
        let mut packages = Vec::new();
        let file = inside(&implementation.file)?;
        match &implementation.lane {
            Lane::Rust { krate, .. } => {
                let built = self.built(&inside(krate)?)?;
                names.extend(built.files.iter().cloned());
                workspace = built.workspace.clone();
                packages = built.taken.clone();
            }
            Lane::C11 {
                sources, include, ..
            } => {
                for path in sources.iter().chain([&implementation.interface]) {
                    names.insert(inside(path)?);
                }
                let own = above(&file).unwrap_or_default();
                files_under(self.root, own, &|_| false, &mut Vec::new(), &mut names)?;
                for dir in include {
                    names.extend(searched(self.root, dir)?);
                }
            }
        }
        names.insert(file);
        let mut files = BTreeMap::new();
        for name in names {
            let bytes = self
                .file(&name)
                .ok_or_else(|| format!("{name} cannot be read"))?;
            files.insert(name, bytes);
        }
        Ok(Account {
            files,
            workspace,
            packages,
        })
    }

    /// What cargo reads of the tree to build the package at `krate`.
    fn built(&self, krate: &str) -> Result<Rc<Built>, String> {
        if let Some(built) = self.built.borrow().get(krate) {
            return Ok(built.clone());
        }
        let built = Rc::new(Built::of(self, krate)?);
        self.built
            .borrow_mut()
            .insert(krate.to_string(), built.clone());
        Ok(built)
    }
}

/// `path`, as a manifest names a file or a directory, as a path from the root; or
/// that it leads out of it.
fn inside(path: &str) -> Result<String, String> {
    joined("", path).ok_or_else(|| {
        format!("{path} leads out of the root the judge reads, so no unit can name it")
    })
}

/// A workspace cargo builds a package in: where its manifest stands, and the
/// manifest.
struct Workspace {
    dir: String,
    manifest: Table,
}

impl Workspace {
    /// The value of the workspace's table under `key`.
    fn get(&self, key: &str) -> Option<&Value> {
        self.manifest.get("workspace")?.get(key)
    }

    /// Whether the workspace's `members` name the package at `dir`.
    fn lists(&self, dir: &str) -> bool {
        texts(self.get("members")).any(|pattern| {
            let whole = joined(&self.dir, pattern);
            whole
                .and_then(|pattern| glob(&pattern))
                .is_some_and(|members| members.is_match(dir))
        })
    }

    /// Whether the workspace's `exclude` leaves the package at `dir` out, as cargo
    /// reads it: one its `members` name is in it all the same.
    fn leaves_out(&self, dir: &str) -> bool {
        !self.lists(dir)
            && texts(self.get("exclude")).any(|named| {
                joined(&self.dir, named).is_some_and(|out| Path::new(dir).starts_with(out))
            })
    }

    /// The manifest as the copy an implementation is judged in holds it: its
    /// `members` are the ones among `packages`, the packages the body's is built
    /// from, and it names no default ones. Cargo reads the manifest of every
    /// member before it builds any, and no other member is anything a body is
    /// built from, so the copy holds none and a change of one moves no key.
    fn of_the_copy(&self, packages: &BTreeSet<String>) -> Result<String, String> {
        let members: Vec<Value> = packages
            .iter()
            .filter(|dir| **dir != self.dir && self.lists(dir))
            .filter_map(|dir| Path::new(dir).strip_prefix(&self.dir).ok()?.to_str())
            .map(Value::from)
            .collect();
        let mut manifest = self.manifest.clone();
        if let Some(table) = manifest.get_mut("workspace").and_then(Value::as_table_mut) {
            table.remove("default-members");
            table.insert("members".to_string(), Value::Array(members));
        }
        toml::to_string(&manifest).map_err(|e| {
            format!(
                "{} cannot be written for a copy: {e}",
                beside(&self.dir, MANIFEST)
            )
        })
    }
}

/// The texts of a list of a manifest.
fn texts(list: Option<&Value>) -> impl Iterator<Item = &str> {
    list.and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
}

/// The expression a glob of a workspace's members is read as; None for a class
/// of characters that is none, which names no member.
fn glob(pattern: &str) -> Option<Regex> {
    let mut expression = String::from("^");
    let mut from = 0;
    for word in GLOB.find_iter(pattern) {
        expression.push_str(&regex::escape(&pattern[from..word.start()]));
        from = word.end();
        match word.as_str() {
            "**" => expression.push_str(".*"),
            "*" => expression.push_str("[^/]*"),
            "?" => expression.push_str("[^/]"),
            class => expression.push_str(&class.replacen("[!", "[^", 1)),
        }
    }
    expression.push_str(&regex::escape(&pattern[from..]));
    expression.push('$');
    Regex::new(&expression).ok()
}

/// What cargo reads of the tree to build one package.
struct Built {
    files: BTreeSet<String>,
    /// The manifest of its workspace, and its text as a copy holds it.
    workspace: Option<(String, String)>,
    /// The packages of a registry it is built from.
    taken: Vec<Package>,
}

impl Built {
    fn of(tree: &Tree<'_>, krate: &str) -> Result<Self, String> {
        let mut files = BTreeSet::new();
        let mut packages: BTreeSet<String> = BTreeSet::new();
        // The names of those packages, the sources cargo's configuration gives, the
        // nearest one's first, and the first dependency taken by no path.
        let mut names: BTreeSet<String> = BTreeSet::new();
        let mut sources = Table::new();
        let mut from_elsewhere: Option<String> = None;
        let mut waiting = vec![krate.to_string()];
        let workspace = workspace_of(tree, krate, &mut files)?;
        let lock_dir = workspace.as_ref().map_or(krate, |found| found.dir.as_str());
        let lock = beside(lock_dir, LOCK);
        if tree.file(&lock).is_some() {
            files.insert(lock.clone());
        }
        if let Some(found) = &workspace {
            // A package at the root of the workspace is a member of it, and
            // what the manifest puts in place of a package is read with it.
            if found.manifest.contains_key("package") {
                waiting.push(found.dir.clone());
            }
            let mut named = Vec::new();
            replaced(&found.manifest, &mut named);
            push_paths(&mut waiting, &found.dir, MANIFEST, named)?;
        }
        let mut dir = Some(krate);
        while let Some(at) = dir {
            for configuration in CONFIGURATIONS {
                let path = beside(at, configuration);
                let Some(table) = tree.table(&path)? else {
                    continue;
                };
                files.insert(path);
                let mut named = Vec::new();
                replaced(&table, &mut named);
                named.extend(texts(table.get("paths")).map(str::to_string));
                push_paths(&mut waiting, at, configuration, named)?;
                for (name, source) in table
                    .get("source")
                    .and_then(Value::as_table)
                    .into_iter()
                    .flatten()
                {
                    sources
                        .entry(name.clone())
                        .or_insert_with(|| source.clone());
                }
                for source in tables_of(table.get("source")) {
                    for kind in ["directory", "local-registry"] {
                        let Some(vendored) = source.get(kind).and_then(Value::as_str) else {
                            continue;
                        };
                        let vendored = named_from(at, configuration, vendored)?;
                        files_under(
                            tree.root,
                            &vendored,
                            &|_| false,
                            &mut Vec::new(),
                            &mut files,
                        )?;
                    }
                }
            }
            dir = above(at);
        }
        while let Some(package) = waiting.pop() {
            if packages.contains(&package) {
                continue;
            }
            // Cargo asks for the manifest itself, where it needs the package.
            let Some(manifest) = tree.table(&beside(&package, MANIFEST))? else {
                continue;
            };
            let inherited = workspace_of(tree, &package, &mut files)?;
            let named = dependencies_of(&package, &manifest, inherited.as_ref())?;
            waiting.extend(named.paths);
            if let Some(dependency) = named.elsewhere {
                from_elsewhere.get_or_insert(format!(
                    "{} takes {dependency} from a registry",
                    beside(&package, MANIFEST)
                ));
            }
            names.extend(name_of_package(&manifest).map(str::to_string));
            files_under(
                tree.root,
                &package,
                &|path| path.join(MANIFEST).is_file(),
                &mut Vec::new(),
                &mut files,
            )?;
            packages.insert(package);
        }
        for package in &packages {
            referenced(tree, package, &mut files)?;
        }
        let workspace = match workspace {
            Some(found) => Some((beside(&found.dir, MANIFEST), found.of_the_copy(&packages)?)),
            None => None,
        };
        let taken = match from_elsewhere {
            Some(why) if !vendored(&sources) => {
                let Some(held) = tree.table(&lock)? else {
                    return Err(format!(
                        "{why}, and no {lock} holds which, so no unit can name what the body is built from"
                    ));
                };
                let body = tree
                    .table(&beside(krate, MANIFEST))?
                    .as_ref()
                    .and_then(name_of_package)
                    .unwrap_or_default()
                    .to_string();
                if !holds_package_of_the_tree(&held, &body) {
                    return Err(format!(
                        "{why}, and {lock} holds no package {body}, so no unit can name what the body is built from: write the lock again"
                    ));
                }
                resolved(&lock, &held, &names)?
            }
            _ => Vec::new(),
        };
        Ok(Self {
            files,
            workspace,
            taken,
        })
    }
}

/// The name of the package `manifest` is of; None for a workspace's alone.
fn name_of_package(manifest: &Table) -> Option<&str> {
    text_at(manifest.get("package")?.as_table()?, "name")
}

/// The text `table` holds under `key`.
fn text_at<'t>(table: &'t Table, key: &str) -> Option<&'t str> {
    table.get(key).and_then(Value::as_str)
}

/// Whether the sources of cargo's configuration put a directory of the tree in the
/// place of crates.io, so that a package of it is one of the tree's files: the
/// source it is replaced with, or the one that is replaced with in turn, is a
/// directory.
fn vendored(sources: &Table) -> bool {
    let mut name = CRATES_IO;
    // As many steps as there are sources: one more is a circle, which cargo refuses.
    for _ in 0..=sources.len() {
        let Some(source) = sources.get(name).and_then(Value::as_table) else {
            return false;
        };
        if ["directory", "local-registry"]
            .iter()
            .any(|kind| source.contains_key(*kind))
        {
            return true;
        }
        let Some(next) = text_at(source, "replace-with") else {
            return false;
        };
        name = next;
    }
    false
}

/// The packages the lock `lock` holds.
fn locked(lock: &Table) -> impl Iterator<Item = &Table> {
    lock.get("package")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_table)
}

/// Whether `lock` holds the package `name` as one of the tree's: one of no source.
fn holds_package_of_the_tree(lock: &Table, name: &str) -> bool {
    locked(lock)
        .any(|package| text_at(package, "name") == Some(name) && !package.contains_key("source"))
}

/// The packages of a registry the lock at `at` resolves for the packages of the
/// tree `names` names, and for what those take in turn: of every kind and for every
/// platform, since cargo reads the manifest of each to resolve any, in the order of
/// their names. A name the lock does not hold is of a package cargo needs for none
/// of them.
fn resolved(at: &str, lock: &Table, names: &BTreeSet<String>) -> Result<Vec<Package>, String> {
    let packages: Vec<&Table> = locked(lock).collect();
    let mut by_name: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (index, package) in packages.iter().enumerate() {
        if let Some(name) = text_at(package, "name") {
            by_name.entry(name).or_default().push(index);
        }
    }
    let mut waiting: Vec<usize> = names
        .iter()
        .filter_map(|name| by_name.get(name.as_str()))
        .flatten()
        .copied()
        .filter(|index| !packages[*index].contains_key("source"))
        .collect();
    let mut seen: BTreeSet<usize> = BTreeSet::new();
    let mut found = BTreeSet::new();
    while let Some(index) = waiting.pop() {
        if !seen.insert(index) {
            continue;
        }
        let package = packages[index];
        if let (Some(name), Some(version), Some(source)) = (
            text_at(package, "name"),
            text_at(package, "version"),
            text_at(package, "source"),
        ) {
            found.insert(Package {
                name: name.to_string(),
                version: version.to_string(),
                source: source.to_string(),
                sha256: text_at(package, "checksum").map(str::to_string),
            });
        }
        // `<name>`, with the version where the lock holds two of the name, and the
        // source where it holds one version from two.
        for dependency in texts(package.get("dependencies")) {
            let mut words = dependency.split(' ');
            let name = words.next().unwrap_or_default();
            let version = words.next();
            let source = words.next().map(|source| source.trim_matches(['(', ')']));
            let before = waiting.len();
            waiting.extend(
                by_name
                    .get(name)
                    .into_iter()
                    .flatten()
                    .copied()
                    .filter(|candidate| {
                        let held = packages[*candidate];
                        version.is_none_or(|version| text_at(held, "version") == Some(version))
                            && source.is_none_or(|source| text_at(held, "source") == Some(source))
                    }),
            );
            if waiting.len() == before {
                return Err(format!(
                    "{at} names the package {dependency}, which it does not hold: write the lock again"
                ));
            }
        }
    }
    Ok(found.into_iter().collect())
}

/// The workspace cargo builds the package at `dir` in, looked for as cargo looks:
/// the package's own, the one its `package.workspace` names, or the first above
/// it that does not leave it out. Each manifest read on the way is one of
/// `files`. None where no manifest under the root is one.
fn workspace_of(
    tree: &Tree<'_>,
    dir: &str,
    files: &mut BTreeSet<String>,
) -> Result<Option<Workspace>, String> {
    let mut at = Some(dir);
    while let Some(here) = at {
        let path = beside(here, MANIFEST);
        if let Some(manifest) = tree.table(&path)? {
            files.insert(path);
            let pointed = manifest
                .get("package")
                .and_then(|package| package.get("workspace"))
                .and_then(Value::as_str);
            if let Some(pointed) = pointed {
                let dir = named_from(here, MANIFEST, pointed)?;
                let path = beside(&dir, MANIFEST);
                let manifest = tree
                    .table(&path)?
                    .ok_or_else(|| format!("{path}: no such file"))?;
                files.insert(path);
                return Ok(Some(Workspace { dir, manifest }));
            }
            if manifest.contains_key("workspace") {
                let found = Workspace {
                    dir: here.to_string(),
                    manifest,
                };
                if here == dir || !found.leaves_out(dir) {
                    return Ok(Some(found));
                }
            }
        }
        at = above(here);
    }
    Ok(None)
}

/// `named`, a path the file `file` of the directory `dir` names, as a path from the
/// root; or that it leads out of it.
fn named_from(dir: &str, file: &str, named: &str) -> Result<String, String> {
    joined(dir, named).ok_or_else(|| {
        format!(
            "{} names {named}, which leads out of the root the judge reads, so no unit can name it",
            beside(dir, file)
        )
    })
}

/// Each of `named`, the directories the file `file` of `dir` names, onto `waiting`.
fn push_paths(
    waiting: &mut Vec<String>,
    dir: &str,
    file: &str,
    named: Vec<String>,
) -> Result<(), String> {
    for path in named {
        waiting.push(named_from(dir, file, &path)?);
    }
    Ok(())
}

/// The tables a table of a manifest holds.
fn tables_of(value: Option<&Value>) -> impl Iterator<Item = &Table> {
    value
        .and_then(Value::as_table)
        .into_iter()
        .flat_map(Table::values)
        .filter_map(Value::as_table)
}

/// The directories `table` puts in place of packages by a path (`patch` and
/// `replace`), onto `into`.
fn replaced(table: &Table, into: &mut Vec<String>) {
    let patches = tables_of(table.get("patch")).flat_map(Table::values);
    let replacements = tables_of(table.get("replace"));
    into.extend(
        patches
            .filter_map(Value::as_table)
            .chain(replacements)
            .filter_map(|entry| entry.get("path")?.as_str())
            .map(str::to_string),
    );
}

/// What a package takes.
#[derive(Default)]
struct Dependencies {
    /// The packages it takes by a path, each its directory from the root.
    paths: Vec<String>,
    /// The first it takes by none, by its name: one of a registry, or of a
    /// repository of Git's.
    elsewhere: Option<String>,
}

/// What the package at `dir` takes: of every kind and every target, one that is
/// optional too, since cargo reads the manifest of each to resolve any; one taken
/// from `workspace` by the path the workspace names.
fn dependencies_of(
    dir: &str,
    manifest: &Table,
    workspace: Option<&Workspace>,
) -> Result<Dependencies, String> {
    let targets = tables_of(manifest.get("target"));
    let mut found = Dependencies::default();
    for holder in std::iter::once(manifest).chain(targets) {
        for table in DEPENDENCY_TABLES {
            let Some(dependencies) = holder.get(*table).and_then(Value::as_table) else {
                continue;
            };
            for (name, dependency) in dependencies {
                if let Some(path) = dependency.get("path").and_then(Value::as_str) {
                    found.paths.push(named_from(dir, MANIFEST, path)?);
                    continue;
                }
                let inherits = dependency.get("workspace").and_then(Value::as_bool);
                let shared = workspace
                    .filter(|_| inherits == Some(true))
                    .and_then(|workspace| {
                        let path = workspace
                            .get("dependencies")?
                            .get(name)?
                            .get("path")?
                            .as_str()?;
                        Some((workspace, path))
                    });
                match shared {
                    Some((workspace, path)) => {
                        found
                            .paths
                            .push(named_from(&workspace.dir, MANIFEST, path)?);
                    }
                    None => {
                        found.elsewhere.get_or_insert_with(|| name.clone());
                    }
                }
            }
        }
    }
    Ok(found)
}

/// The files the sources of the library of the package at `package` name by a
/// path, and those a source so named names in turn, into `files`. A name of no
/// file there is left to the compiler, which refuses the body where it reads it.
fn referenced(tree: &Tree<'_>, package: &str, files: &mut BTreeSet<String>) -> Result<(), String> {
    let mut waiting: Vec<String> = files
        .iter()
        .filter(|path| {
            path.ends_with(".rs")
                && Path::new(path).strip_prefix(package).is_ok_and(|within| {
                    !NOT_OF_THE_LIBRARY.iter().any(|dir| within.starts_with(dir))
                })
        })
        .cloned()
        .collect();
    while let Some(path) = waiting.pop() {
        let Some(bytes) = tree.file(&path) else {
            continue;
        };
        let Some(source) = std::str::from_utf8(&bytes)
            .ok()
            .and_then(|text| text.parse::<TokenStream>().ok())
        else {
            continue;
        };
        let mut names = Names::of(package, &path);
        names.items(source);
        if let Some(why) = names.refused {
            return Err(format!("{path} {why}"));
        }
        for named in names.found {
            if !files.contains(&named) && tree.file(&named).is_some() {
                if named.ends_with(".rs") {
                    waiting.push(named.clone());
                }
                files.insert(named);
            }
        }
    }
    Ok(())
}

/// The files one Rust source names by a path, as the compiler resolves each.
struct Names<'a> {
    package: &'a str,
    /// The directory of the source.
    dir: &'a str,
    /// The directory a module the source declares in line is read below.
    modules: String,
    /// The modules in line the reading is in.
    inline: Vec<String>,
    found: Vec<String>,
    /// Why a path the source names is of no file a unit can name.
    refused: Option<String>,
}

impl<'a> Names<'a> {
    fn of(package: &'a str, path: &'a str) -> Self {
        let dir = above(path).unwrap_or_default();
        let stem = Path::new(path)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or_default();
        let modules = match stem {
            "mod" | "lib" | "main" => dir.to_string(),
            stem => beside(dir, stem),
        };
        Self {
            package,
            dir,
            modules,
            inline: Vec::new(),
            found: Vec::new(),
            refused: None,
        }
    }

    /// Read the tokens of a source, or of a group of one.
    fn items(&mut self, tokens: TokenStream) {
        let tokens: Vec<TokenTree> = tokens.into_iter().collect();
        for (at, token) in tokens.iter().enumerate() {
            let TokenTree::Group(group) = token else {
                continue;
            };
            let before = &tokens[..at];
            if group.delimiter() == Delimiter::Bracket && is_attribute(before) {
                self.attribute(group.stream());
                continue;
            }
            if let [.., TokenTree::Ident(name), TokenTree::Punct(bang)] = before {
                if bang.as_char() == '!'
                    && ["include", "include_str", "include_bytes"]
                        .iter()
                        .any(|includes| name == includes)
                {
                    self.included(group);
                    continue;
                }
            }
            let module = match before {
                [.., TokenTree::Ident(word), TokenTree::Ident(name)] if word == "mod" => {
                    Some(name.to_string())
                }
                _ => None,
            };
            let in_line = module.is_some();
            self.inline.extend(module);
            self.items(group.stream());
            if in_line {
                self.inline.pop();
            }
        }
    }

    /// Read an attribute: `path = "..."`, alone or under `cfg_attr`.
    fn attribute(&mut self, tokens: TokenStream) {
        let tokens: Vec<TokenTree> = tokens.into_iter().collect();
        for (at, token) in tokens.iter().enumerate() {
            match (token, tokens.get(at + 1), tokens.get(at + 2)) {
                (
                    TokenTree::Ident(word),
                    Some(TokenTree::Punct(is)),
                    Some(TokenTree::Literal(literal)),
                ) if word == "path" && is.as_char() == '=' => {
                    if let Some(named) = text_of(literal) {
                        // A module declared at the top of the source is read
                        // beside it, one declared in line below its modules.
                        let dir = if self.inline.is_empty() {
                            self.dir.to_string()
                        } else {
                            beside(&self.modules, &self.inline.join("/"))
                        };
                        self.name(&dir, &named);
                    }
                }
                (TokenTree::Ident(word), Some(TokenTree::Group(group)), _)
                    if word == "cfg_attr" =>
                {
                    self.attribute(group.stream());
                }
                _ => {}
            }
        }
    }

    /// Read what `include!`, `include_str!` or `include_bytes!` is given: a text,
    /// beside the source, or a `concat!` of texts, the first of which may be the
    /// directory of the package. A path from the directory a build script
    /// writes is of no file of the tree; one from any other variable of the
    /// environment is of a file no unit can name.
    fn included(&mut self, given: &Group) {
        let given: Vec<TokenTree> = given.stream().into_iter().collect();
        match given.as_slice() {
            [TokenTree::Literal(literal), ..] => {
                if let Some(named) = text_of(literal) {
                    self.name(self.dir, &named);
                }
            }
            [TokenTree::Ident(word), TokenTree::Punct(_), TokenTree::Group(parts), ..]
                if word == "concat" =>
            {
                let mut of_the_package = false;
                let mut named = String::new();
                let parts: Vec<TokenTree> = parts.stream().into_iter().collect();
                for (at, part) in parts.iter().enumerate() {
                    match part {
                        TokenTree::Literal(literal) => match text_of(literal) {
                            Some(text) => named.push_str(&text),
                            None => return,
                        },
                        TokenTree::Punct(_) => {}
                        TokenTree::Ident(word) if word == "env" => {}
                        TokenTree::Group(variable) => {
                            let variable = variable.stream().into_iter().next();
                            let variable = match &variable {
                                Some(TokenTree::Literal(literal)) => text_of(literal),
                                _ => None,
                            };
                            match variable.as_deref() {
                                Some("CARGO_MANIFEST_DIR") if at <= 2 => of_the_package = true,
                                Some("OUT_DIR") | None => return,
                                Some(variable) => {
                                    self.refuse(format!(
                                        "includes a file by the variable {variable} of the environment, which no unit can name"
                                    ));
                                    return;
                                }
                            }
                        }
                        TokenTree::Ident(_) => return,
                    }
                }
                if of_the_package {
                    self.name(self.package, named.trim_start_matches('/'));
                } else {
                    self.name(self.dir, &named);
                }
            }
            _ => {}
        }
    }

    /// The file `named` from `dir`.
    fn name(&mut self, dir: &str, named: &str) {
        match joined(dir, named) {
            Some(path) => self.found.push(path),
            None => self.refuse(format!(
                "names {named}, which leads out of the root the judge reads, so no unit can name it"
            )),
        }
    }

    fn refuse(&mut self, why: String) {
        self.refused.get_or_insert(why);
    }
}

/// Whether what follows `before` in brackets is an attribute: `#`, or `#!`.
fn is_attribute(before: &[TokenTree]) -> bool {
    let sign =
        |token: &TokenTree, sign: char| matches!(token, TokenTree::Punct(p) if p.as_char() == sign);
    match before {
        [.., last] if sign(last, '#') => true,
        [.., hash, bang] => sign(hash, '#') && sign(bang, '!'),
        _ => false,
    }
}

/// The text a literal is, where it is one.
fn text_of(literal: &Literal) -> Option<String> {
    match syn::Lit::new(literal.clone()) {
        syn::Lit::Str(text) => Some(text.value()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formal::WorkDir;
    use crate::limits::Limits;

    /// A tree of `files`, each its path from the root and its text.
    fn tree_of(files: &[(&str, &str)]) -> WorkDir {
        let dir = WorkDir::new("test-seams-inputs").expect("a working directory");
        for (name, text) in files {
            let path = dir.path().join(name);
            std::fs::create_dir_all(path.parent().expect("a directory")).expect("made");
            std::fs::write(path, text).expect("written");
        }
        dir
    }

    /// The files the account of a Rust body at `a/src/lib.rs` of the crate `a`
    /// holds, or why it is refused.
    fn account_of(files: &[(&str, &str)]) -> Result<Vec<String>, String> {
        let dir = tree_of(files);
        let implementation = Implementation {
            seam: "seam.scxml".to_string(),
            lane: Lane::Rust {
                krate: "a".to_string(),
                ty: "A".to_string(),
            },
            file: "a/src/lib.rs".to_string(),
            interface: "crate::generated::seam".to_string(),
            mutants: Vec::new(),
            limits: Limits::none(),
            weight: 1,
        };
        Tree::new(dir.path())
            .account(&implementation, Vec::new())
            .map(|account| account.files.into_keys().collect())
    }

    const A: (&str, &str) = ("a/Cargo.toml", "[package]\nname = \"a\"\n");

    /// Turns red if a path is read otherwise than from its directory, or one
    /// that leads out of the root is read as one within it.
    #[test]
    fn a_path_is_read_from_its_directory_and_never_out_of_the_root() {
        assert_eq!(joined("a/b", "../c/./d").as_deref(), Some("a/c/d"));
        assert_eq!(joined("", "a//b").as_deref(), Some("a/b"));
        assert_eq!(joined("a", "..").as_deref(), Some(""));
        assert_eq!(joined("a", "../.."), None);
        assert_eq!(joined("a", "/etc/hosts"), None);
    }

    /// Every way cargo takes a package by a path: a dependency of each kind,
    /// of a target and an optional one, one the workspace names, one put in
    /// place of a registry's by the workspace or by cargo's configuration, and
    /// what those take in turn. Turns red if one is left out, a package no
    /// one takes is held, or a package of a registry is looked for.
    #[test]
    fn each_package_taken_by_a_path_is_read_whole() {
        let package = "[package]\nname = \"p\"\n";
        let held = account_of(&[
            (
                "Cargo.toml",
                "[workspace]\nmembers = [\"a\", \"unread\"]\nexclude = [\"built\"]\n\
                 [workspace.dependencies]\nshared = { path = \"shared\" }\n\
                 [patch.crates-io]\npatched = { path = \"patched\" }\n",
            ),
            (
                ".cargo/config.toml",
                "[patch.crates-io]\nconfigured = { path = \"configured\" }\n\
                 [source.vendored]\ndirectory = \"vendor\"\n",
            ),
            ("vendor/heap/Cargo.toml", package),
            (
                "Cargo.lock",
                "version = 4\n\
                 [[package]]\nname = \"a\"\nversion = \"0.1.0\"\ndependencies = [\"serde\"]\n\
                 [[package]]\nname = \"serde\"\nversion = \"1.0.0\"\n\
                 source = \"registry+https://github.com/rust-lang/crates.io-index\"\n\
                 checksum = \"00\"\n",
            ),
            (
                "a/Cargo.toml",
                "[package]\nname = \"a\"\n\
                 [dependencies]\nplain = { path = \"../plain\" }\nserde = \"1\"\n\
                 maybe = { path = \"../maybe\", optional = true }\n\
                 shared = { workspace = true }\n\
                 [dev-dependencies]\ntested = { path = \"../tested\" }\n\
                 [build-dependencies]\nbuilt = { path = \"../built\" }\n\
                 [target.'cfg(unix)'.dependencies]\nof_unix = { path = \"../of_unix\" }\n",
            ),
            ("a/src/lib.rs", "pub struct A;\n"),
            (
                "plain/Cargo.toml",
                "[package]\nname = \"plain\"\n[dependencies]\ndeep = { path = \"deep\" }\n",
            ),
            ("plain/deep/Cargo.toml", package),
            ("plain/deep/src/lib.rs", ""),
            ("plain/nested/Cargo.toml", package),
            ("plain/CMakeLists.txt", ""),
            ("plain/out/CMakeCache.txt", ""),
            ("maybe/Cargo.toml", package),
            ("shared/Cargo.toml", package),
            ("patched/Cargo.toml", package),
            ("configured/Cargo.toml", package),
            ("tested/Cargo.toml", package),
            ("built/Cargo.toml", package),
            ("of_unix/Cargo.toml", package),
            ("unread/Cargo.toml", package),
        ]);
        assert_eq!(
            held.expect("an account"),
            [
                ".cargo/config.toml",
                "Cargo.lock",
                "Cargo.toml",
                "a/Cargo.toml",
                "a/src/lib.rs",
                "built/Cargo.toml",
                "configured/Cargo.toml",
                "maybe/Cargo.toml",
                "of_unix/Cargo.toml",
                "patched/Cargo.toml",
                "plain/CMakeLists.txt",
                "plain/Cargo.toml",
                "plain/deep/Cargo.toml",
                "plain/deep/src/lib.rs",
                "shared/Cargo.toml",
                "tested/Cargo.toml",
                "vendor/heap/Cargo.toml",
            ]
        );
    }

    /// Every way a source names a file by a path, resolved as the compiler
    /// resolves it, and what a source so named names in turn. Turns red if one
    /// is left out or resolved from another directory, a text that is no path
    /// of a file is read as one, or a source no library is built from is read.
    #[test]
    fn each_file_a_source_names_outside_its_package_is_read() {
        let held = account_of(&[
            A,
            (
                "a/src/lib.rs",
                "#[path = \"../../shared/one.rs\"]\nmod one;\n\
                 #[cfg_attr(unix, path = \"../../shared/two.rs\")]\nmod two;\n\
                 mod inline {\n    #[path = \"../../../shared/three.rs\"]\n    mod three;\n}\n\
                 fn f() { let path = \"../../shared/unnamed.rs\"; }\n",
            ),
            (
                "a/src/deep.rs",
                "mod inline {\n    #[path = \"../../../../shared/four.rs\"]\n    mod four;\n}\n",
            ),
            (
                "a/src/data.rs",
                "const A: &[u8] = include_bytes!(\"../../shared/five.bin\");\n\
                 const B: &str = include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/../shared/six.txt\"));\n\
                 const C: &str = include_str!(concat!(env!(\"OUT_DIR\"), \"/built.rs\"));\n\
                 const D: &str = include_str!(\"../../shared/missing.txt\");\n",
            ),
            (
                "a/tests/t.rs",
                "const T: &str = include_str!(\"../../shared/unnamed.rs\");\n",
            ),
            ("shared/one.rs", "include!(\"seven.rs\");\n"),
            ("shared/two.rs", ""),
            ("shared/three.rs", ""),
            ("shared/four.rs", ""),
            ("shared/five.bin", ""),
            ("shared/six.txt", ""),
            ("shared/seven.rs", ""),
            ("shared/unnamed.rs", ""),
        ]);
        let held = held.expect("an account");
        let shared: Vec<&str> = held
            .iter()
            .filter_map(|path| path.strip_prefix("shared/"))
            .collect();
        assert_eq!(
            shared,
            ["five.bin", "four.rs", "one.rs", "seven.rs", "six.txt", "three.rs", "two.rs"]
        );
        assert!(held.contains(&"a/tests/t.rs".to_string()));
    }

    /// A file outside the root is in no unit, so what names one is refused
    /// rather than read. Turns red if a path out of the root, an absolute one
    /// or one of the environment is let through.
    #[test]
    fn what_leads_out_of_the_root_is_refused() {
        let refused = |files: &[(&str, &str)]| account_of(files).expect_err("refused");
        let dependency = refused(&[
            (
                "a/Cargo.toml",
                "[package]\nname = \"a\"\n[dependencies]\nout = { path = \"../../out\" }\n",
            ),
            ("a/src/lib.rs", ""),
        ]);
        assert!(
            dependency.starts_with("a/Cargo.toml names ../../out, which leads out of the root"),
            "{dependency}"
        );
        for (source, said) in [
            (
                "const A: &str = include_str!(\"/etc/hosts\");\n",
                "a/src/lib.rs names /etc/hosts, which leads out of the root",
            ),
            (
                "#[path = \"../../../out.rs\"]\nmod out;\n",
                "a/src/lib.rs names ../../../out.rs, which leads out of the root",
            ),
            (
                "include!(concat!(env!(\"PLACE\"), \"/x.rs\"));\n",
                "a/src/lib.rs includes a file by the variable PLACE of the environment",
            ),
        ] {
            let found = refused(&[A, ("a/src/lib.rs", source)]);
            assert!(found.starts_with(said), "{found}");
        }
        let unread = refused(&[("a/Cargo.toml", "[package\n"), ("a/src/lib.rs", "")]);
        assert!(
            unread.starts_with("a/Cargo.toml cannot be read: "),
            "{unread}"
        );
    }

    /// A seam document is found wherever it stands in the tree, by its start
    /// tag. Turns red if one in a hidden directory, in what a build wrote or in
    /// another repository's checkout is one of the tree's, or another kind of
    /// document is a seam.
    #[test]
    fn the_seam_documents_are_those_of_the_tree() {
        let seam = "<scxml sce:kind=\"seam\"/>\n";
        let dir = tree_of(&[
            ("seams/one.scxml", seam),
            ("two.scxml", seam),
            ("seams/chart.scxml", "<scxml/>\n"),
            (".held/three.scxml", seam),
            ("Cargo.toml", ""),
            ("target/four.scxml", seam),
            ("out/CMakeCache.txt", ""),
            ("out/five.scxml", seam),
            ("other/.git", "gitdir: elsewhere\n"),
            ("other/six.scxml", seam),
        ]);
        assert_eq!(
            seam_documents(dir.path()).expect("walked"),
            BTreeSet::from(["seams/one.scxml".to_string(), "two.scxml".to_string()])
        );
    }

    /// Turns red if a glob names a member cargo's does not, or misses one.
    #[test]
    fn a_workspace_lists_its_members_by_globs() {
        let named = |pattern: &str, dir: &str| glob(pattern).is_some_and(|g| g.is_match(dir));
        assert!(named("libs/*", "libs/bytes"));
        assert!(!named("libs/*", "libs/bytes/deep"));
        assert!(named("libs/**", "libs/bytes/deep"));
        assert!(named("lib?/[ab]x", "libs/ax"));
        assert!(!named("lib?/[!ab]x", "libs/ax"));
        assert!(!named("libs", "libs/bytes"));
        assert!(!named("a.b", "a+b"));
    }
}
