// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The allowlist of docs/adr/0169, D13 and D14: what a downstream repository
//! may hold beside its documents, judged at the revision of SCE it pins by
//! `sce-codegen formal allowlist`.
//!
//! Every file the repository tracks that is code is one of three things, or it
//! is refused (`formal/allowlist`):
//!
//! 1. **Generated.** A file of a tree the repository declares
//!    (`tools/codegen/trees`, docs/adr/0097) whose bytes are what the pinned
//!    generator writes for the repository's documents: each tree is
//!    materialized through the action cache into a scratch directory and held
//!    to the checkout as `sce-codegen materialize` would write it. A file of the
//!    tree edited by hand, one the generator no longer writes and one it
//!    writes that the checkout lacks are each refused.
//! 2. **The body of a declared seam.** A Rust file a seams manifest
//!    (`schemas/sce-formal-seams.v1.schema.json`) names as the body of an
//!    implementation, read as written and holding nothing but what implements
//!    the generator's signatures: `use` of the generated units and of
//!    `core::mem::{replace, swap, take}`, constants, the implementing types,
//!    and impls of the seam's operations trait and abstraction trait for them,
//!    each with no function the trait does not declare. Every path of more than
//!    one segment names a generated unit, the body's own items, a parameter or
//!    a primitive; a call reaches nothing else, since a method is called on a
//!    value whose type was named so. A `static` anywhere is state two calls
//!    share outside their fields, a hidden channel (D13), and is refused, as is
//!    `unsafe`, a nested item but a constant, and a macro but a panic, an
//!    assertion and `matches!`. A body in another lane than Rust is refused
//!    whole: the checker reads Rust first (D14).
//! 3. **Exempted.** A file an exemption of the allowlist manifest matches,
//!    with its reason. An exemption with no reason, one that waives no file and,
//!    given the base the candidate is judged against, one the base's list does
//!    not have are refused: the list only shrinks (D9's rule, which D14 takes).
//!
//! What is code is a closed list: a file whose name ends in an extension of a
//! language on it, a build description on it, or a file that starts with
//! `#!`. Every other file (a document, a manifest, a text) is data and is not
//! judged here: a document is judged by its own obligations.
//!
//! The manifest's wire form is `schemas/sce-formal-allowlist.v1.schema.json`; its
//! paths are read from the root of the Git work tree that holds it, and the
//! files judged are the ones Git tracks there.

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use proc_macro2::TokenStream;
use serde::Deserialize;
use syn::parse::ParseStream;
use syn::punctuated::Punctuated;
use syn::visit::Visit;
use syn::{Expr, ImplItem, Item, ItemImpl, ItemUse, Token, UseTree};

use super::models::Report;
use super::seam_rule;
use super::seams::{self, Implementation, Lane};
use super::{FormalError, WorkDir};
use crate::action::jobs::Jobs;
use crate::action::{generation, materialize, store, tree as trees};
use crate::forge::generator::SeamRustNames;

/// The surface's stability (`SCE_WIRE_CONTRACTS.md`), which the header of
/// `schemas/sce-formal-allowlist.v1.schema.json` repeats.
pub const ALLOWLIST_SCHEMA_STATUS: &str = "pre-release";

/// The version of the manifest this judge reads.
pub const VERSION: u32 = 1;

/// The methods of a seam's abstraction trait, as the template of a seam's Rust
/// unit declares them (`tools/codegen/templates/forge/rust/seam.rs.jinja2`).
pub const ABSTRACTION_METHODS: &[&str] = &["abstract_state", "invariant"];

/// The macros a body may write: a panic, an assertion and `matches!`, whose
/// arguments the checker reads as expressions.
pub const MACROS: &[&str] = &[
    "panic",
    "assert",
    "assert_eq",
    "assert_ne",
    "debug_assert",
    "debug_assert_eq",
    "debug_assert_ne",
    "unreachable",
    "matches",
];

/// The primitive types, whose associated items (`u32::MAX`) a body may name.
const PRIMITIVES: &[&str] = &[
    "bool", "char", "str", "u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64",
    "i128", "isize", "f32", "f64",
];

/// The languages a file is code in, each by the extensions of its files.
const LANGUAGES: &[(&str, &[&str])] = &[
    (RUST, &["rs"]),
    ("C", &["c", "h"]),
    (
        "C++",
        &[
            "cc", "cpp", "cxx", "c++", "hh", "hpp", "hxx", "h++", "ipp", "inl", "tpp",
        ],
    ),
    ("Go", &["go"]),
    ("Kotlin", &["kt", "kts"]),
    ("Java", &["java"]),
    ("Python", &["py", "pyi", "pyw"]),
    ("Swift", &["swift"]),
    ("JavaScript", &["js", "mjs", "cjs", "jsx"]),
    ("TypeScript", &["ts", "mts", "cts", "tsx"]),
    ("Lua", &["lua"]),
    ("shell", &["sh", "bash", "zsh", "ksh", "fish"]),
    ("PowerShell", &["ps1", "psm1"]),
    ("Perl", &["pl", "pm"]),
    ("Ruby", &["rb"]),
    ("C#", &["cs"]),
    ("Zig", &["zig"]),
    ("CMake", &["cmake"]),
    ("make", &["mk"]),
    ("Gradle", &["gradle"]),
    ("WebAssembly", &["wat", "wasm"]),
];

/// The build descriptions that are code by their name.
const BUILD_FILES: &[(&str, &str)] = &[
    ("Makefile", "make"),
    ("GNUmakefile", "make"),
    ("makefile", "make"),
    ("CMakeLists.txt", "CMake"),
    ("Dockerfile", "Dockerfile"),
    ("Containerfile", "Dockerfile"),
    ("BUILD", "Bazel"),
    ("BUILD.bazel", "Bazel"),
    ("WORKSPACE", "Bazel"),
];

/// The language the checker reads.
const RUST: &str = "Rust";

/// What a file that starts with `#!` is code in.
const SCRIPT: &str = "a script";

/// An allowlist manifest.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub v: u32,
    /// The seams manifest whose implementations the repository holds, from
    /// the work tree's root; none where it holds none.
    #[serde(default)]
    pub seams: Option<String>,
    #[serde(default)]
    pub exemptions: Vec<Exemption>,
}

/// An exemption: the files it waives, by a pattern from the work tree's root,
/// and why.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exemption {
    /// Components between `/`, each a name in which `*` matches any run of
    /// characters, or `**`, any number of components.
    pub files: String,
    pub reason: String,
}

/// How to judge a manifest.
#[derive(Debug, Clone, Copy, Default)]
pub struct Options<'a> {
    /// The revision the candidate is judged against: an exemption its list
    /// does not have is refused.
    pub base: Option<&'a str>,
}

/// Read a manifest's text.
pub fn parse(text: &str) -> Result<Manifest, String> {
    let manifest: Manifest =
        serde_json::from_str(text).map_err(|e| format!("not an allowlist manifest: {e}"))?;
    if manifest.v != VERSION {
        return Err(format!(
            "the manifest is of version {}, and this judge reads version {VERSION} (\"v\": {VERSION})",
            manifest.v
        ));
    }
    Ok(manifest)
}

/// What the manifest declares that is not a manifest: a path that is not one
/// from the work tree's root, or an exemption named twice. An exemption with
/// no reason is no problem of the declaration: it is refused as
/// `formal/allowlist`, as D14 has it.
pub fn declared(manifest: &Manifest) -> Vec<String> {
    let mut problems = Vec::new();
    let mut seen = BTreeSet::new();
    let path_problem = |what: &str, path: &str| -> Option<String> {
        if path.is_empty()
            || path.starts_with('/')
            || path.contains('\\')
            || path.contains(char::is_whitespace)
            || path
                .split('/')
                .any(|c| c.is_empty() || c == "." || c == "..")
        {
            Some(format!(
                "{what} {path:?} is no path from the work tree's root: components between /, none empty, . or .., and no space"
            ))
        } else {
            None
        }
    };
    if let Some(seams) = &manifest.seams {
        problems.extend(path_problem("the seams manifest", seams));
    }
    for exemption in &manifest.exemptions {
        problems.extend(path_problem("the exemption", &exemption.files));
        if !seen.insert(exemption.files.as_str()) {
            problems.push(format!("the exemption {} is named twice", exemption.files));
        }
    }
    problems
}

/// Whether `path` matches `pattern`, component by component: a component of
/// the pattern matches one of the path as [`trees::wildcard`] has it, and `**`
/// matches any number of components, none included.
pub fn pattern_matches(pattern: &str, path: &str) -> bool {
    fn from(pattern: &[&str], path: &[&str]) -> bool {
        match pattern.split_first() {
            None => path.is_empty(),
            Some((&"**", rest)) => (0..=path.len()).any(|skip| from(rest, &path[skip..])),
            Some((head, rest)) => path
                .split_first()
                .is_some_and(|(first, tail)| trees::wildcard(head, first) && from(rest, tail)),
        }
    }
    let pattern: Vec<&str> = pattern.split('/').collect();
    let path: Vec<&str> = path.split('/').collect();
    from(&pattern, &path)
}

/// The language `file` (from the work tree at `root`) is code in, or none for a
/// file of data.
fn language(root: &Path, file: &str) -> Option<&'static str> {
    let name = trees::leaf(file);
    if let Some((_, language)) = BUILD_FILES.iter().find(|(build, _)| *build == name) {
        return Some(*language);
    }
    if let Some((_, extension)) = name.rsplit_once('.') {
        if let Some((language, _)) = LANGUAGES
            .iter()
            .find(|(_, extensions)| extensions.contains(&extension))
        {
            return Some(*language);
        }
    }
    let mut head = [0u8; 2];
    let starts = std::fs::File::open(root.join(file))
        .and_then(|mut opened| std::io::Read::read_exact(&mut opened, &mut head))
        .is_ok();
    (starts && head == *b"#!").then_some(SCRIPT)
}

/// Judge the downstream checkout that holds the allowlist manifest at
/// `manifest_path`. Every file Git tracks there that is code is generated, the
/// body of a declared seam or exempted, or it is refused.
pub fn check(
    manifest_path: &Path,
    options: &Options<'_>,
    report: &mut Report<'_>,
) -> Result<(), FormalError> {
    let jobs = Jobs::of_environment(NonZeroUsize::MIN);
    let shown = manifest_path.display().to_string();
    let declaration = |problems: Vec<String>| FormalError::Declaration {
        manifest: shown.clone(),
        problems,
    };
    let text = std::fs::read_to_string(manifest_path)
        .map_err(|e| declaration(vec![format!("cannot be read: {e}")]))?;
    let manifest = parse(&text).map_err(|problem| declaration(vec![problem]))?;
    let problems = declared(&manifest);
    if !problems.is_empty() {
        return Err(declaration(problems));
    }
    let root = super::work_tree_root(manifest_path, "an allowlist manifest")?;
    let files = tracked(&root)?;
    let mut judging = Judging {
        root: &root,
        refusals: Vec::new(),
        judged: BTreeSet::new(),
    };
    let generated = judging.generated(&jobs, report)?;
    let bodies = match &manifest.seams {
        Some(seams) => judging.bodies(seams, report)?,
        None => 0,
    };
    let exempted = judging.exempted(&manifest, &files, report);
    if let Some(base) = options.base {
        let grown = grown(manifest_path, &manifest, base, report)?;
        judging.refusals.extend(grown);
    }
    let code = files
        .iter()
        .filter(|file| language(&root, file).is_some())
        .count();
    (report.out)(&format!(
        "{} file(s) tracked, {code} of them code: {generated} generated, {bodies} bod(y/ies) of a declared seam, {exempted} exempted",
        files.len()
    ));
    if judging.refusals.is_empty() {
        (report.out)(&format!("{shown}: every file is allowed"));
        Ok(())
    } else {
        for refusal in &judging.refusals {
            (report.out)(&format!("FAIL {refusal}"));
        }
        Err(FormalError::Allowlist {
            manifest: shown,
            refusals: judging.refusals,
        })
    }
}

/// A judgement of one checkout as it goes: the refusals, in the order found,
/// and the files the first two classes judged.
struct Judging<'a> {
    root: &'a Path,
    refusals: Vec<String>,
    judged: BTreeSet<String>,
}

impl Judging<'_> {
    /// Hold every committed tree the checkout declares to what the pinned
    /// generator writes of it; the count of the files that are.
    fn generated(&mut self, jobs: &Jobs, report: &mut Report<'_>) -> Result<usize, FormalError> {
        let root = self.root;
        if !root.join(trees::MANIFEST_DIRECTORY).is_dir() {
            (report.out)(&format!(
                "no tree is declared ({}): no file is generated",
                trees::MANIFEST_DIRECTORY
            ));
            return Ok(0);
        }
        let unavailable = |tool: &str, detail: String| FormalError::ToolUnavailable {
            tool: tool.to_string(),
            detail,
        };
        let manifests = trees::trees(root).map_err(|e| FormalError::Declaration {
            manifest: trees::MANIFEST_DIRECTORY.to_string(),
            problems: vec![e.to_string()],
        })?;
        let binary = std::env::current_exe().map_err(|e| {
            unavailable(
                "the pinned generator",
                format!("this program cannot name its own binary: {e}"),
            )
        })?;
        let generator = generation::Generator::for_checkout(root, &binary)
            .map_err(|e| unavailable("the pinned generator", e.to_string()))?;
        let store = store::LocalStore::for_this_machine().ok_or_else(|| {
            unavailable(
                "an action cache",
                "none of SCE_ACTION_CACHE, XDG_CACHE_HOME and HOME is set".to_string(),
            )
        })?;
        let mut accepted = 0;
        for manifest in manifests {
            let expanded = manifest
                .expand(root)
                .map_err(|e| FormalError::Declaration {
                    manifest: trees::MANIFEST_DIRECTORY.to_string(),
                    problems: vec![e.to_string()],
                })?;
            if !expanded.committed {
                continue;
            }
            let into = WorkDir::new("allowlist")?;
            let made =
                match materialize::materialize(&generator, &store, jobs, &expanded, into.path()) {
                    Ok(made) => made,
                    Err(materialize::MaterializeError::Io(e)) => {
                        return Err(unavailable(
                            "a working directory",
                            format!("tree {}: {e}", expanded.name),
                        ))
                    }
                    Err(refused) => {
                        self.refusals.push(format!(
                            "tree {}: the pinned generator does not write it: {refused}",
                            expanded.name
                        ));
                        continue;
                    }
                };
            let differences = materialize::compare(&expanded, root, into.path()).map_err(|e| {
                unavailable(
                    "a working directory",
                    format!("tree {}: {e}", expanded.name),
                )
            })?;
            let mut differing = BTreeSet::new();
            for difference in differences {
                let (file, why) = match difference {
                    materialize::Difference::Differs(file) => {
                        (file, "not the bytes the pinned generator writes")
                    }
                    materialize::Difference::NotProduced(file) => (
                        file,
                        "headed as generated, and the pinned generator does not write it",
                    ),
                    materialize::Difference::NotCommitted(file) => (
                        file,
                        "the pinned generator writes it, and the checkout does not hold it",
                    ),
                };
                self.refusals
                    .push(format!("{file}: {why} (tree {})", expanded.name));
                self.judged.insert(file.clone());
                differing.insert(file);
            }
            let held: Vec<&String> = made
                .files
                .iter()
                .filter(|file| !differing.contains(*file) && root.join(file).is_file())
                .collect();
            accepted += held.len();
            (report.out)(&format!(
                "tree {}: {} file(s) are what the pinned generator writes",
                expanded.name,
                held.len()
            ));
            self.judged.extend(held.into_iter().cloned());
        }
        Ok(accepted)
    }

    /// Read every body the seams manifest at `seams` declares; the count of
    /// the files read.
    fn bodies(&mut self, seams: &str, report: &mut Report<'_>) -> Result<usize, FormalError> {
        let manifest = seams::read_manifest(&self.root.join(seams))?;
        let problems = seams::declared(&manifest, self.root);
        if !problems.is_empty() {
            return Err(FormalError::Declaration {
                manifest: seams.to_string(),
                problems,
            });
        }
        let mut by_file: BTreeMap<String, Vec<Implementation>> = BTreeMap::new();
        for implementation in seams::implementations_of(&manifest) {
            by_file
                .entry(implementation.file.clone())
                .or_default()
                .push(implementation);
        }
        let count = by_file.len();
        for (file, implementations) in by_file {
            self.judged.insert(file.clone());
            if let Some(other) = implementations
                .iter()
                .find(|i| !matches!(i.lane, Lane::Rust { .. }))
            {
                self.refusals.push(format!(
                    "{file}: the body of {} is in {}, a lane the checker does not read: refused whole (docs/adr/0169, D14)",
                    other.label(),
                    other.lane.name()
                ));
                continue;
            }
            let mut declared = Vec::new();
            for implementation in &implementations {
                let reading = seams::reading(self.root, implementation).map_err(|problem| {
                    FormalError::Declaration {
                        manifest: seams.to_string(),
                        problems: vec![problem],
                    }
                })?;
                let Lane::Rust { ty, .. } = &implementation.lane else {
                    unreachable!("a body of another lane is refused above");
                };
                declared.push(Declared::of(ty, &implementation.interface, reading.names));
            }
            let text = std::fs::read_to_string(self.root.join(&file)).map_err(|e| {
                FormalError::Declaration {
                    manifest: seams.to_string(),
                    problems: vec![format!("{file}: cannot be read: {e}")],
                }
            })?;
            let found = judge_body(&file, &text, &declared);
            if found.is_empty() {
                let types: Vec<&str> = declared.iter().map(|d| d.ty.as_str()).collect();
                (report.out)(&format!(
                    "{file}: {} implement(s) the generator's signatures alone",
                    types.join(", ")
                ));
            }
            self.refusals.extend(found);
        }
        Ok(count)
    }

    /// Hold every file of `files` the first two classes did not judge that is
    /// code to the exemptions of `manifest`; the count of the files exempted.
    fn exempted(
        &mut self,
        manifest: &Manifest,
        files: &[String],
        report: &mut Report<'_>,
    ) -> usize {
        let mut waived = vec![0usize; manifest.exemptions.len()];
        for exemption in &manifest.exemptions {
            if exemption.reason.trim().is_empty() {
                self.refusals.push(format!(
                    "{}: an exemption with no reason, which waives nothing (docs/adr/0169, D4 and D14)",
                    exemption.files
                ));
            }
        }
        let unjudged: Vec<&String> = files
            .iter()
            .filter(|file| !self.judged.contains(*file))
            .collect();
        for file in unjudged {
            let Some(language) = language(self.root, file) else {
                continue;
            };
            let by = manifest.exemptions.iter().position(|exemption| {
                !exemption.reason.trim().is_empty() && pattern_matches(&exemption.files, file)
            });
            if let Some(at) = by {
                waived[at] += 1;
                continue;
            }
            self.refusals.push(if language == RUST {
                format!(
                    "{file}: a Rust file that is not generated, is no body of a declared seam, and is not exempted"
                )
            } else {
                format!(
                    "{file}: a file in {language}, a language the checker does not read: refused whole, and not exempted"
                )
            });
        }
        for (exemption, count) in manifest.exemptions.iter().zip(&waived) {
            if exemption.reason.trim().is_empty() {
                continue;
            }
            if *count == 0 {
                self.refusals.push(format!(
                    "{}: an exemption that waives no file the checker would refuse",
                    exemption.files
                ));
            } else {
                (report.out)(&format!(
                    "{}: {count} file(s) exempted: {}",
                    exemption.files, exemption.reason
                ));
            }
        }
        waived.iter().sum()
    }
}

/// The files Git tracks in the work tree at `root`, by their paths from it,
/// that are files there (a submodule is a repository of its own).
fn tracked(root: &Path) -> Result<Vec<String>, FormalError> {
    let listed = git(root, &["ls-files", "-z", "--cached"])?;
    if !listed.status.success() {
        return Err(FormalError::ToolUnavailable {
            tool: "git".to_string(),
            detail: format!(
                "cannot list the files of {}: {}",
                root.display(),
                String::from_utf8_lossy(&listed.stderr).trim()
            ),
        });
    }
    Ok(listed
        .stdout
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
        .map(|path| String::from_utf8_lossy(path).into_owned())
        .filter(|path| root.join(path).is_file())
        .collect())
}

/// Run git in `dir` with `args`, the variables that would point it elsewhere
/// removed.
fn git(dir: &Path, args: &[&str]) -> Result<Output, FormalError> {
    Command::new("git")
        .arg("-C")
        .arg(dir)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .args(args)
        .output()
        .map_err(|e| FormalError::ToolUnavailable {
            tool: "git".to_string(),
            detail: format!("cannot run git in {}: {e}", dir.display()),
        })
}

/// The exemptions of `manifest` the list at `base` does not have, each refused: the
/// list only shrinks. None where `base` holds no list, since the candidate
/// introduces it.
fn grown(
    manifest_path: &Path,
    manifest: &Manifest,
    base: &str,
    report: &mut Report<'_>,
) -> Result<Vec<String>, FormalError> {
    let shown = manifest_path.display().to_string();
    let dir = manifest_path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .map_or_else(|| PathBuf::from("."), Path::to_path_buf);
    let name = manifest_path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let commit = git(
        &dir,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{base}^{{commit}}"),
        ],
    )?;
    if !commit.status.success() {
        return Err(FormalError::Declaration {
            manifest: shown,
            problems: vec![format!(
                "the base {base} is no commit of the repository that holds it"
            )],
        });
    }
    let before = git(&dir, &["show", &format!("{base}:./{name}")])?;
    if !before.status.success() {
        (report.out)(&format!(
            "{base} holds no allowlist at {shown}: this commit introduces it"
        ));
        return Ok(Vec::new());
    }
    let before = parse(&String::from_utf8_lossy(&before.stdout)).map_err(|problem| {
        FormalError::Declaration {
            manifest: shown.clone(),
            problems: vec![format!("as {base} holds it: {problem}")],
        }
    })?;
    let had: BTreeSet<&str> = before.exemptions.iter().map(|e| e.files.as_str()).collect();
    Ok(manifest
        .exemptions
        .iter()
        .filter(|exemption| !had.contains(exemption.files.as_str()))
        .map(|exemption| {
            format!(
                "{}: an exemption the list at {base} does not have, and the list only shrinks (docs/adr/0169, D9 and D14)",
                exemption.files
            )
        })
        .collect())
}

/// What a body's file may hold of one implementation it holds.
pub struct Declared {
    /// The implementing type, by the name it is declared by.
    pub ty: String,
    /// The path of the module the seam's Rust unit is a sibling in, from the
    /// crate's root (`crate::generated`): every generated unit the body may
    /// name is under it.
    pub generated: Vec<String>,
    /// The names of the seam's Rust unit.
    pub names: SeamRustNames,
}

impl Declared {
    /// The implementation of type `ty` (as a seams manifest spells it) whose
    /// seam's Rust unit is the module `interface`, named as `names`.
    pub fn of(ty: &str, interface: &str, names: SeamRustNames) -> Self {
        let body = seam_rule::Body {
            file: "",
            module: &[],
            type_spelling: ty,
        };
        let mut generated: Vec<String> = interface.split("::").map(str::to_string).collect();
        generated.pop();
        Self {
            ty: body.ident().to_string(),
            generated,
            names,
        }
    }
}

/// Every refusal of the body in `file`, whose text is `text` and which holds the
/// implementations `declared`; none where it holds nothing but what implements
/// the generator's signatures.
pub fn judge_body(file: &str, text: &str, declared: &[Declared]) -> Vec<String> {
    let parsed = match syn::parse_file(text) {
        Ok(parsed) => parsed,
        Err(e) => return vec![format!("{file}: no Rust the checker reads: {e}")],
    };
    let mut reader = BodyReader {
        file,
        declared,
        named: BTreeSet::new(),
        refusals: Vec::new(),
    };
    for item in &parsed.items {
        reader.name(item);
    }
    for item in &parsed.items {
        reader.item(item);
    }
    reader.refusals
}

/// A name a `use` binds, with the path it binds it to; or a glob.
enum Leaf {
    Name { path: Vec<String>, bound: String },
    Glob(Vec<String>),
}

/// Every name `tree` binds, under `prefix`.
fn leaves(tree: &UseTree, prefix: &mut Vec<String>, found: &mut Vec<Leaf>) {
    match tree {
        UseTree::Path(path) => {
            prefix.push(path.ident.to_string());
            leaves(&path.tree, prefix, found);
            prefix.pop();
        }
        UseTree::Name(name) if name.ident == "self" => found.push(Leaf::Name {
            path: prefix.clone(),
            bound: prefix.last().cloned().unwrap_or_default(),
        }),
        UseTree::Name(name) => {
            let mut path = prefix.clone();
            path.push(name.ident.to_string());
            found.push(Leaf::Name {
                path,
                bound: name.ident.to_string(),
            });
        }
        UseTree::Rename(rename) => {
            let mut path = prefix.clone();
            path.push(rename.ident.to_string());
            found.push(Leaf::Name {
                path,
                bound: rename.rename.to_string(),
            });
        }
        UseTree::Glob(_) => found.push(Leaf::Glob(prefix.clone())),
        UseTree::Group(group) => {
            for tree in &group.items {
                leaves(tree, prefix, found);
            }
        }
    }
}

/// The names a body binds or declares and its refusals, as it is read.
struct BodyReader<'a> {
    file: &'a str,
    declared: &'a [Declared],
    /// Every name a path of more than one segment may start at: a generated
    /// item a `use` binds, an item the body declares, a parameter.
    named: BTreeSet<String>,
    refusals: Vec<String>,
}

impl BodyReader<'_> {
    fn refuse(&mut self, what: String) {
        let refusal = format!("{}: {what}", self.file);
        if !self.refusals.contains(&refusal) {
            self.refusals.push(refusal);
        }
    }

    /// Whether `path` names an item under the module of a generated unit.
    fn generated(&self, path: &[String]) -> bool {
        self.declared
            .iter()
            .any(|d| path.len() > d.generated.len() && path.starts_with(&d.generated))
    }

    /// Whether `path` is a function of `core::mem` the body may call.
    fn moves(path: &[String]) -> bool {
        matches!(path, [krate, module, function]
            if (krate == "core" || krate == "std")
                && module == "mem"
                && seam_rule::MEM.contains(&function.as_str()))
    }

    /// Bind the names `item` declares or imports from a generated unit.
    fn name(&mut self, item: &Item) {
        match item {
            Item::Use(used) if used.leading_colon.is_none() => {
                let mut found = Vec::new();
                leaves(&used.tree, &mut Vec::new(), &mut found);
                for leaf in found {
                    if let Leaf::Name { path, bound } = leaf {
                        if self.generated(&path) || Self::moves(&path) {
                            self.named.insert(bound);
                        }
                    }
                }
            }
            Item::Const(item) => {
                self.named.insert(item.ident.to_string());
            }
            Item::Struct(item) => {
                self.named.insert(item.ident.to_string());
            }
            Item::Enum(item) => {
                self.named.insert(item.ident.to_string());
            }
            _ => {}
        }
    }

    /// Judge one item of the body's file.
    fn item(&mut self, item: &Item) {
        match item {
            Item::Use(used) => self.used(used),
            Item::Const(item) => self.visit_item_const(item),
            Item::Struct(item) => {
                self.implementing(&item.ident.to_string());
                self.visit_item_struct(item);
            }
            Item::Enum(item) => {
                self.implementing(&item.ident.to_string());
                self.visit_item_enum(item);
            }
            Item::Impl(item) => self.implemented(item),
            Item::Static(item) => self.refuse(format!(
                "the static {}: state two calls share outside the fields of their body, a hidden channel (docs/adr/0169, D13)",
                item.ident
            )),
            Item::Fn(item) => self.refuse(format!(
                "the function {}: a function the generator's signatures do not declare",
                item.sig.ident
            )),
            other => self.refuse(format!(
                "{}: an item the generator's signatures do not declare",
                kind(other)
            )),
        }
    }

    /// Refuse a type `name` no implementation the file holds is of.
    fn implementing(&mut self, name: &str) {
        if !self.declared.iter().any(|d| d.ty == name) {
            self.refuse(format!(
                "the type {name}: a type no implementation of a seam this file holds is of"
            ));
        }
    }

    /// Judge a `use`: each name it binds is of a generated unit or of
    /// `core::mem`.
    fn used(&mut self, used: &ItemUse) {
        let mut found = Vec::new();
        leaves(&used.tree, &mut Vec::new(), &mut found);
        for leaf in found {
            match leaf {
                Leaf::Glob(prefix) => self.refuse(format!(
                    "use {}::*: a glob binds names the checker cannot read",
                    prefix.join("::")
                )),
                Leaf::Name { path, .. }
                    if used.leading_colon.is_none()
                        && (self.generated(&path) || Self::moves(&path)) => {}
                Leaf::Name { path, .. } => self.refuse(format!(
                    "use {}: names what the generator did not write",
                    path.join("::")
                )),
            }
        }
    }

    /// Judge an impl: of the operations trait or the abstraction trait of a
    /// seam its type implements, with no function the trait does not declare.
    fn implemented(&mut self, item: &ItemImpl) {
        if item.unsafety.is_some() {
            self.refuse("an unsafe impl: what it promises no checker reads".to_string());
        }
        let ty = seam_rule::type_ident(&item.self_ty).unwrap_or_default();
        let of: Vec<&Declared> = self.declared.iter().filter(|d| d.ty == ty).collect();
        if of.is_empty() {
            self.refuse(format!(
                "an impl for {ty}, a type no implementation of a seam this file holds is of"
            ));
            return;
        }
        let Some((_, trait_path, _)) = &item.trait_ else {
            self.refuse(format!(
                "{ty}: an impl of no trait, whose functions the generator's signatures do not declare"
            ));
            return;
        };
        let trait_name = trait_path
            .segments
            .last()
            .map(|segment| segment.ident.to_string())
            .unwrap_or_default();
        let methods: Vec<String> = if of.iter().any(|d| d.names.operations_trait == trait_name) {
            of.iter()
                .filter(|d| d.names.operations_trait == trait_name)
                .flat_map(|d| d.names.operations.iter().cloned())
                .collect()
        } else if of.iter().any(|d| d.names.abstraction_trait == trait_name) {
            ABSTRACTION_METHODS
                .iter()
                .map(|m| (*m).to_string())
                .collect()
        } else {
            self.refuse(format!(
                "{ty}: an impl of {trait_name}, which is no trait the generator declared of its seam"
            ));
            return;
        };
        for inner in &item.items {
            match inner {
                ImplItem::Fn(function) if methods.contains(&function.sig.ident.to_string()) => {}
                ImplItem::Fn(function) => self.refuse(format!(
                    "{ty}: the function {}, which {trait_name} does not declare",
                    function.sig.ident
                )),
                _ => self.refuse(format!(
                    "{ty}: an item of its impl of {trait_name} that is no function the trait declares"
                )),
            }
        }
        self.visit_item_impl(item);
    }

    /// Judge a path: one of more than one segment starts at a name the body
    /// binds or declares, `Self`, a primitive, the module of a generated unit
    /// or `core::mem`.
    fn path(&mut self, path: &syn::Path) {
        let segments: Vec<String> = path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect();
        if path.leading_colon.is_some() {
            self.refuse(format!(
                "::{}: a path from outside the crate, which the generator did not write",
                segments.join("::")
            ));
            return;
        }
        let [head, _, ..] = segments.as_slice() else {
            return;
        };
        let allowed = head == "Self"
            || self.named.contains(head)
            || PRIMITIVES.contains(&head.as_str())
            || (head == "crate" && self.generated(&segments))
            || Self::moves(&segments);
        if !allowed {
            self.refuse(format!(
                "{}: names what the generator did not write",
                segments.join("::")
            ));
        }
    }

    /// Judge a macro: a panic, an assertion or `matches!`, whose arguments are
    /// read as expressions.
    fn macro_call(&mut self, called: &syn::Macro) {
        let name = called
            .path
            .segments
            .last()
            .map(|segment| segment.ident.to_string())
            .unwrap_or_default();
        if called.path.segments.len() != 1 || !MACROS.contains(&name.as_str()) {
            self.refuse(format!(
                "the macro {}!: the checker reads no macro but a panic, an assertion and matches!",
                called
                    .path
                    .segments
                    .iter()
                    .map(|segment| segment.ident.to_string())
                    .collect::<Vec<_>>()
                    .join("::")
            ));
            return;
        }
        let read = if name == "matches" {
            called.parse_body_with(|input: ParseStream<'_>| -> syn::Result<Vec<Expr>> {
                let scrutinee: Expr = input.parse()?;
                input.parse::<TokenStream>()?;
                Ok(vec![scrutinee])
            })
        } else {
            called
                .parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated)
                .map(|arguments| arguments.into_iter().collect::<Vec<Expr>>())
        };
        match read {
            Ok(arguments) => {
                for argument in &arguments {
                    self.visit_expr(argument);
                }
            }
            Err(e) => self.refuse(format!(
                "the macro {name}!: its arguments are no expressions the checker reads: {e}"
            )),
        }
    }
}

impl<'ast> Visit<'ast> for BodyReader<'_> {
    /// An item met inside another: a function's body, or a constant's value.
    fn visit_item(&mut self, item: &'ast Item) {
        match item {
            Item::Const(inner) => {
                self.named.insert(inner.ident.to_string());
                syn::visit::visit_item_const(self, inner);
            }
            Item::Static(inner) => self.refuse(format!(
                "the static {}: state two calls share outside the fields of their body, a hidden channel (docs/adr/0169, D13)",
                inner.ident
            )),
            other => self.refuse(format!(
                "{} inside a function: an item the generator's signatures do not declare",
                kind(other)
            )),
        }
    }

    fn visit_path(&mut self, path: &'ast syn::Path) {
        self.path(path);
        syn::visit::visit_path(self, path);
    }

    fn visit_macro(&mut self, called: &'ast syn::Macro) {
        self.macro_call(called);
    }

    fn visit_attribute(&mut self, attribute: &'ast syn::Attribute) {
        if attribute.path().is_ident("derive") {
            let mut derived = Vec::new();
            // A list that is no list of paths derives nothing the compiler takes.
            let _ = attribute.parse_nested_meta(|meta| {
                derived.push(meta.path.clone());
                Ok(())
            });
            for path in &derived {
                self.path(path);
            }
        }
        syn::visit::visit_attribute(self, attribute);
    }

    fn visit_type_param(&mut self, param: &'ast syn::TypeParam) {
        self.named.insert(param.ident.to_string());
        syn::visit::visit_type_param(self, param);
    }

    fn visit_expr_unsafe(&mut self, block: &'ast syn::ExprUnsafe) {
        self.refuse("an unsafe block: what it reaches no checker reads".to_string());
        syn::visit::visit_expr_unsafe(self, block);
    }

    fn visit_signature(&mut self, signature: &'ast syn::Signature) {
        if signature.unsafety.is_some() {
            self.refuse(format!(
                "the unsafe function {}: what it reaches no checker reads",
                signature.ident
            ));
        }
        syn::visit::visit_signature(self, signature);
    }
}

/// What an item is, as a refusal names it.
fn kind(item: &Item) -> String {
    match item {
        Item::Const(item) => format!("the constant {}", item.ident),
        Item::Enum(item) => format!("the enum {}", item.ident),
        Item::ExternCrate(item) => format!("extern crate {}", item.ident),
        Item::Fn(item) => format!("the function {}", item.sig.ident),
        Item::ForeignMod(_) => "an extern block".to_string(),
        Item::Impl(_) => "an impl".to_string(),
        Item::Macro(item) => format!(
            "the macro {}!",
            item.mac
                .path
                .segments
                .iter()
                .map(|segment| segment.ident.to_string())
                .collect::<Vec<_>>()
                .join("::")
        ),
        Item::Mod(item) => format!("the module {}", item.ident),
        Item::Static(item) => format!("the static {}", item.ident),
        Item::Struct(item) => format!("the struct {}", item.ident),
        Item::Trait(item) => format!("the trait {}", item.ident),
        Item::TraitAlias(item) => format!("the trait alias {}", item.ident),
        Item::Type(item) => format!("the type alias {}", item.ident),
        Item::Union(item) => format!("the union {}", item.ident),
        Item::Use(_) => "a use".to_string(),
        _ => "an item the checker cannot read".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;

    /// One change of a valid manifest the schema must refuse, by what it breaks.
    type Mutation = (&'static str, fn(&mut Value));

    const MANIFEST: &str = r#"{
  "v": 1,
  "seams": "docs/formal/seams.json",
  "exemptions": [
    {"files": "crates/*/build.rs", "reason": "writes the version the binary reports"},
    {"files": "tools/**", "reason": "the scripts that regenerate the trees"}
  ]
}"#;

    /// A body of the seam `link_tx` that keeps to the generator's signatures,
    /// as backends/rust/link-runtime/src/link_tx_bodies.rs writes one.
    const BODY: &str = r#"
use crate::generated::init_outcome::InitOutcome;
use crate::generated::link_tx::{LinkTx, LinkTxBytesFrameMax, LinkTxWorld};
use crate::generated::tx_result::TxResult;

pub const TRIES: u32 = 3;

#[derive(Debug)]
pub struct CountingLinkTx {
    staged: LinkTxBytesFrameMax,
}

impl<W: LinkTxWorld> LinkTx<W> for CountingLinkTx {
    fn init(_world: &mut W) -> Result<Self, InitOutcome> {
        Ok(Self {
            staged: LinkTxBytesFrameMax::new(),
        })
    }

    fn tx(&mut self, world: &mut W, frame: &LinkTxBytesFrameMax) -> TxResult {
        self.staged.clone_from(frame);
        for _ in 0..TRIES {
            if matches!(world.transmit(&self.staged), TxResult::Sent) {
                return TxResult::Sent;
            }
        }
        assert!(u32::MAX > TRIES, "a bound past the integers");
        TxResult::Dropped
    }
}

#[cfg(kani)]
impl crate::generated::link_tx::LinkTxAbstraction for CountingLinkTx {
    fn abstract_state(&self) -> crate::generated::link_tx::LinkTxState {
        crate::generated::link_tx::LinkTxState::initial()
    }
}
"#;

    fn schema() -> Value {
        serde_json::from_str(include_str!(
            "../../../../schemas/sce-formal-allowlist.v1.schema.json"
        ))
        .expect("the allowlist schema is JSON")
    }

    fn validator(schema: &Value) -> jsonschema::JSONSchema {
        jsonschema::JSONSchema::options()
            .with_draft(jsonschema::Draft::Draft7)
            .compile(schema)
            .expect("the allowlist schema compiles")
    }

    /// The seam `link_tx` as its Rust unit names it.
    fn link_tx() -> Vec<Declared> {
        vec![Declared::of(
            "CountingLinkTx",
            "crate::generated::link_tx",
            SeamRustNames {
                operations_trait: "LinkTx".to_string(),
                world_trait: "LinkTxWorld".to_string(),
                abstraction_trait: "LinkTxAbstraction".to_string(),
                operations: vec!["init".to_string(), "tx".to_string()],
                world_calls: vec!["transmit".to_string()],
                handles: Vec::new(),
                byte_strings: vec!["LinkTxBytesFrameMax".to_string()],
                texts: Vec::new(),
                enumerations: vec!["TxResult".to_string(), "InitOutcome".to_string()],
                below: Vec::new(),
            },
        )]
    }

    /// The refusals of `BODY` with `from` replaced by `to`, which must be
    /// in it once.
    fn refusals_of(from: &str, to: &str) -> Vec<String> {
        assert_eq!(
            BODY.matches(from).count(),
            1,
            "{from:?} is in the body once"
        );
        judge_body("bodies.rs", &BODY.replace(from, to), &link_tx())
    }

    #[test]
    fn schema_file_declares_status() {
        assert_eq!(
            schema()["x-sce-schema-status"].as_str(),
            Some(ALLOWLIST_SCHEMA_STATUS),
            "schemas/sce-formal-allowlist.v1.schema.json x-sce-schema-status disagrees with \
             ALLOWLIST_SCHEMA_STATUS; SCE_WIRE_CONTRACTS.md requires one commit to move both",
        );
    }

    /// Turns red if a manifest the judge reads leaves the schema, or the
    /// judge stops reading one the schema describes.
    #[test]
    fn an_allowlist_validates_against_the_wire_schema() {
        let manifest = parse(MANIFEST).expect("the manifest is read");
        assert!(declared(&manifest).is_empty(), "{:?}", declared(&manifest));
        assert_eq!(manifest.exemptions.len(), 2);
        let schema = schema();
        let instance: Value = serde_json::from_str(MANIFEST).expect("the manifest is JSON");
        let found: Vec<String> = match validator(&schema).validate(&instance) {
            Ok(()) => Vec::new(),
            Err(errors) => errors.map(|e| e.to_string()).collect(),
        };
        assert!(found.is_empty(), "{found:?}");
        assert_eq!(
            schema["properties"]["v"]["const"].as_u64(),
            Some(u64::from(VERSION))
        );
    }

    /// Turns red if the schema accepts a manifest the judge refuses: each
    /// case changes one field of a manifest first shown valid, and the judge
    /// refuses it too, as a declaration or as `formal/allowlist`.
    #[test]
    fn the_allowlist_schema_rejects_what_the_judge_refuses() {
        let schema = schema();
        let held = validator(&schema);
        let valid: Value = serde_json::from_str(MANIFEST).expect("the manifest is JSON");
        assert!(
            held.validate(&valid).is_ok(),
            "the control manifest must be valid, or a refusal below shows nothing"
        );
        let cases: [Mutation; 6] = [
            ("another version", |m| m["v"] = serde_json::json!(2)),
            ("a member the manifest does not have", |m| {
                m["note"] = serde_json::json!("x");
            }),
            ("an exemption with no reason", |m| {
                m["exemptions"][0]["reason"] = serde_json::json!(" ");
            }),
            ("an exemption that names no files", |m| {
                m["exemptions"][0]
                    .as_object_mut()
                    .expect("an exemption is an object")
                    .remove("files");
            }),
            ("a pattern that climbs out of the work tree", |m| {
                m["exemptions"][1]["files"] = serde_json::json!("../elsewhere/*.rs");
            }),
            ("a seams manifest from the file system's root", |m| {
                m["seams"] = serde_json::json!("/etc/seams.json");
            }),
        ];
        for (case, change) in cases {
            let mut changed = valid.clone();
            change(&mut changed);
            assert!(held.validate(&changed).is_err(), "{case} must be refused");
            let judged = parse(&changed.to_string()).map(|manifest| {
                let mut problems = declared(&manifest);
                problems.extend(
                    manifest
                        .exemptions
                        .iter()
                        .filter(|e| e.reason.trim().is_empty())
                        .map(|e| format!("{}: no reason", e.files)),
                );
                problems
            });
            assert!(
                judged.is_err() || judged.as_ref().is_ok_and(|p| !p.is_empty()),
                "the judge must refuse {case} too: {judged:?}"
            );
        }
    }

    /// Turns red if a pattern matches across a component it should not, or
    /// `**` stops matching no component or several.
    #[test]
    fn a_pattern_matches_component_by_component() {
        assert!(pattern_matches("tools/*.sh", "tools/regenerate.sh"));
        assert!(!pattern_matches("tools/*.sh", "tools/ci/regenerate.sh"));
        assert!(pattern_matches("tools/**", "tools/ci/regenerate.sh"));
        assert!(pattern_matches("tools/**/*.sh", "tools/regenerate.sh"));
        assert!(pattern_matches(
            "crates/*/build.rs",
            "crates/machines/build.rs"
        ));
        assert!(!pattern_matches(
            "crates/*/build.rs",
            "crates/machines/src/build.rs"
        ));
        assert!(!pattern_matches("tools", "tools/regenerate.sh"));
    }

    /// Turns red if the methods the checker admits of an abstraction trait are
    /// not the ones the template of a seam's Rust unit declares.
    #[test]
    fn the_abstraction_methods_are_the_ones_the_template_declares() {
        let template =
            include_str!("../../../../tools/codegen/templates/forge/rust/seam.rs.jinja2");
        for method in ABSTRACTION_METHODS {
            assert!(
                template.contains(&format!("fn {method}(&self)")),
                "the seam template declares no {method}"
            );
        }
    }

    /// Turns red if a body that keeps to the generator's signatures is
    /// refused: the control every case below changes one line of.
    #[test]
    fn a_body_that_implements_the_signatures_alone_is_allowed() {
        let found = judge_body("bodies.rs", BODY, &link_tx());
        assert!(found.is_empty(), "{found:?}");
    }

    /// Turns red if the checker admits a function the operations trait does
    /// not declare, an inherent impl, or a free function.
    #[test]
    fn a_body_declares_no_function_the_generator_did_not() {
        let undeclared = refusals_of(
            "        TxResult::Dropped\n    }\n}",
            "        TxResult::Dropped\n    }\n\n    fn flush(&mut self) {}\n}",
        );
        assert!(
            undeclared
                .iter()
                .any(|r| r.contains("the function flush, which LinkTx does not declare")),
            "{undeclared:?}"
        );
        let inherent = refusals_of(
            "#[cfg(kani)]",
            "impl CountingLinkTx {\n    fn reset(&mut self) {}\n}\n\n#[cfg(kani)]",
        );
        assert!(
            inherent.iter().any(|r| r.contains("an impl of no trait")),
            "{inherent:?}"
        );
        let free = refusals_of("pub const TRIES", "fn helper() {}\n\npub const TRIES");
        assert!(
            free.iter().any(|r| r.contains("the function helper")),
            "{free:?}"
        );
    }

    /// Turns red if the checker admits a call, a type or an import of what the
    /// generator did not write.
    #[test]
    fn a_body_names_nothing_the_generator_did_not_write() {
        let call = refusals_of(
            "        self.staged.clone_from(frame);\n",
            "        self.staged.clone_from(frame);\n        std::fs::write(\"log\", b\"tx\").ok();\n",
        );
        assert!(
            call.iter()
                .any(|r| r.contains("std::fs::write: names what the generator did not write")),
            "{call:?}"
        );
        let import = refusals_of(
            "use crate::generated::tx_result::TxResult;\n",
            "use crate::generated::tx_result::TxResult;\nuse std::cell::Cell;\n",
        );
        assert!(
            import
                .iter()
                .any(|r| r.contains("use std::cell::Cell: names what the generator did not write")),
            "{import:?}"
        );
        let elsewhere = refusals_of(
            "            staged: LinkTxBytesFrameMax::new(),",
            "            staged: crate::helpers::frame(),",
        );
        assert!(
            elsewhere.iter().any(
                |r| r.contains("crate::helpers::frame: names what the generator did not write")
            ),
            "{elsewhere:?}"
        );
        let printed = refusals_of(
            "        TxResult::Dropped\n",
            "        println!(\"dropped\");\n        TxResult::Dropped\n",
        );
        assert!(
            printed.iter().any(|r| r.contains("the macro println!")),
            "{printed:?}"
        );
    }

    /// Turns red if the checker admits a `static`, at the top of the file or
    /// inside a function, or `unsafe`.
    #[test]
    fn a_body_shares_no_state_outside_its_fields() {
        let shared = refusals_of(
            "pub const TRIES: u32 = 3;",
            "pub const TRIES: u32 = 3;\npub static SENT: u32 = 0;",
        );
        assert!(
            shared
                .iter()
                .any(|r| r.contains("the static SENT") && r.contains("a hidden channel")),
            "{shared:?}"
        );
        let inner = refusals_of(
            "        self.staged.clone_from(frame);\n",
            "        static SEEN: u32 = 0;\n        self.staged.clone_from(frame);\n",
        );
        assert!(
            inner.iter().any(|r| r.contains("the static SEEN")),
            "{inner:?}"
        );
        let unchecked = refusals_of(
            "        TxResult::Dropped\n",
            "        unsafe { core::hint::unreachable_unchecked() }\n",
        );
        assert!(
            unchecked.iter().any(|r| r.contains("an unsafe block")),
            "{unchecked:?}"
        );
    }
}
