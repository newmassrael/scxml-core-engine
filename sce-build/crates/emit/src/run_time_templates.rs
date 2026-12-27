// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The template tree a run reads: the generator's own on disk, or the copy compiled
//! into this binary (ADR 0097, amendment of 2026-11-29).
//!
//! The compiled-in tree is addressed by the path it has in the
//! generator's sources, [`RUN_TIME_TREE`], the way the tree on disk is
//! addressed under the root of the tree that holds it. A template directory is
//! therefore spelled one way whichever copy a run reads, and every caller that
//! joins a backend's directory onto the template base keeps doing so; which
//! copy a path is read from is decided by the run ([`RunTimeFiles`]), never by
//! the path. Every read of the template tree goes through this module or
//! through [`crate::generator::template_scope`], which asks it.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::generator_witness::RUN_TIME_TREE;
use crate::run_time_files::{RunTimeFiles, COMPILED_IN, VARIABLE};
use crate::template_registry::EMBEDDED_TEMPLATES;

/// A template a loader reads: a file of the tree on disk, or the text compiled
/// into this binary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TemplateFile {
    Disk(PathBuf),
    CompiledIn(&'static str),
}

/// The templates this program read from the tree on disk ([`templates_read`]).
static READ: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());

/// The template files this program has read from the tree on disk, for the list
/// of what a run read. None where the run reads the templates compiled into it
/// ([`TemplateFile::on_disk`]).
///
/// Said where a template is read and by no one who asks for one: a backend's
/// loader has a scope that can be listed beforehand, and a host's peer table, a
/// keyed pool or a server's program is rendered from a template of its own, which
/// each route that renders one would have to name again.
pub fn templates_read() -> BTreeSet<PathBuf> {
    READ.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .clone()
}

impl TemplateFile {
    /// The template's text, the file it is read from being one of
    /// [`templates_read`] from then on.
    pub fn read(&self) -> io::Result<Cow<'static, str>> {
        match self {
            TemplateFile::Disk(path) => {
                READ.lock()
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .insert(path.clone());
                fs::read_to_string(path).map(Cow::Owned)
            }
            TemplateFile::CompiledIn(text) => Ok(Cow::Borrowed(*text)),
        }
    }

    /// The file on disk, for a template that is one: what a depfile can name.
    /// A compiled-in template is part of the program, which a build names by
    /// the program and an action by the generator's run-time digest.
    pub fn on_disk(&self) -> Option<&Path> {
        match self {
            TemplateFile::Disk(path) => Some(path.as_path()),
            TemplateFile::CompiledIn(_) => None,
        }
    }
}

impl fmt::Display for TemplateFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TemplateFile::Disk(path) => write!(f, "{}", path.display()),
            TemplateFile::CompiledIn(_) => f.write_str("the copy compiled into this generator"),
        }
    }
}

/// The path under the template tree's root that `path`, a path of the
/// compiled-in tree, names, `/`-separated and empty for the root; `None`
/// when `run_time` reads the tree on disk. A path a compiled-in run is given
/// that is not under [`RUN_TIME_TREE`] is refused: no file of it is compiled
/// in, and reading it from disk would read a file the action does not name.
pub fn compiled_in_name(run_time: RunTimeFiles, path: &Path) -> Result<Option<String>, String> {
    if run_time == RunTimeFiles::SourceTree {
        return Ok(None);
    }
    let relative = path.strip_prefix(RUN_TIME_TREE).map_err(|_| {
        format!(
            "{} is no path of the template tree compiled into this generator, which a run \
             that reads it ({VARIABLE}={COMPILED_IN}) names under {RUN_TIME_TREE}",
            path.display()
        )
    })?;
    let parts: Vec<String> = relative
        .components()
        .map(|part| part.as_os_str().to_string_lossy().into_owned())
        .collect();
    Ok(Some(parts.join("/")))
}

/// [`compiled_in_name`] for this run.
fn compiled_in_name_for_this_run(path: &Path) -> Result<Option<String>, String> {
    let run_time = RunTimeFiles::of_this_run().map_err(|e| e.to_string())?;
    compiled_in_name(run_time, path)
}

/// The template at `path`, a path the template base of this run
/// ([`crate::locate_template_base`]) leads to: the file on disk, or the
/// compiled-in text of a run that reads those.
pub fn template_file(path: &Path) -> io::Result<TemplateFile> {
    let name = compiled_in_name_for_this_run(path)
        .map_err(|detail| io::Error::new(io::ErrorKind::NotFound, detail))?;
    let Some(name) = name else {
        return Ok(TemplateFile::Disk(path.to_path_buf()));
    };
    EMBEDDED_TEMPLATES
        .iter()
        .find(|(embedded, _)| *embedded == name)
        .map(|&(_, text)| TemplateFile::CompiledIn(text))
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::NotFound,
                format!("no template {name} is compiled into this generator"),
            )
        })
}

/// The text of the template at `path` ([`template_file`]).
pub fn read_template(path: &Path) -> io::Result<Cow<'static, str>> {
    template_file(path)?.read()
}

/// Whether `dir` is a directory of this run's template tree: for a run that
/// reads the compiled-in tree, the root or a directory a template is under.
pub fn is_template_directory(dir: &Path) -> bool {
    match compiled_in_name_for_this_run(dir) {
        Ok(Some(name)) => is_compiled_in_directory(&name),
        Ok(None) => dir.exists(),
        Err(_) => false,
    }
}

/// Whether `name`, a path under the template tree's root, is the root or a
/// directory of the compiled-in tree.
fn is_compiled_in_directory(name: &str) -> bool {
    let prefix = format!("{name}/");
    name.is_empty()
        || EMBEDDED_TEMPLATES
            .iter()
            .any(|(embedded, _)| embedded.starts_with(prefix.as_str()))
}

/// The names of the files directly in `dir`, a directory of this run's
/// template tree, in no particular order; none for a directory that is not one.
pub fn file_names_in(dir: &Path) -> Vec<String> {
    match compiled_in_name_for_this_run(dir) {
        Ok(Some(name)) => {
            let prefix = if name.is_empty() {
                String::new()
            } else {
                format!("{name}/")
            };
            EMBEDDED_TEMPLATES
                .iter()
                .filter_map(|(embedded, _)| embedded.strip_prefix(prefix.as_str()))
                .filter(|rest| !rest.contains('/'))
                .map(str::to_string)
                .collect()
        }
        Ok(None) => fs::read_dir(dir)
            .map(|entries| {
                entries
                    .flatten()
                    .map(|entry| entry.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default(),
        Err(_) => Vec::new(),
    }
}

/// The digest of the generator's run-time files as this binary carries them:
/// [`crate::generator_witness::run_time_digest_hex`] of the templates and schemas
/// `build.rs` compiled in, taken when it compiled them.
///
/// A run on a checkout of the generator's own sources reads those files from
/// the checkout, each an input of the generation that reads it. A run on any
/// other checkout reads the compiled-in copies (`crate::run_time_files`), so its
/// action names them by this value beside `sce_build::GENERATOR_SOURCE_DIGEST`
/// (`action::identity::RunTime`, ADR 0097, amendment of 2026-11-29).
pub const GENERATOR_RUN_TIME_DIGEST: &str = env!("SCE_GENERATOR_RUN_TIME_DIGEST");

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generator_witness::{run_time_digest_hex, Library, RUN_TIME_SCHEMAS};

    /// The emitter's own build script hands the compiler the digest of the files a
    /// run reads and watches files of the tree, and nothing else: what
    /// `the_cores_build_script_hands_the_compiler_only_what_the_tree_determines` of
    /// `generator_witness` asks of the script of the core.
    #[test]
    fn the_emitters_build_script_hands_the_compiler_only_what_the_tree_determines() {
        let root = Path::new(crate::PACKAGE_DIR).join("..");
        let digest = run_time_digest_hex(&root).expect("the run-time files are readable");
        crate::test_build_instructions::BuildScript {
            out_dir: Path::new(env!("OUT_DIR")),
            package: &Path::new(crate::PACKAGE_DIR).join("crates/emit"),
            root: &root,
            derived: &[("SCE_GENERATOR_RUN_TIME_DIGEST", &digest)],
            inputs: &Library::Emitter
                .files()
                .chain(RUN_TIME_SCHEMAS.iter().copied())
                .chain([RUN_TIME_TREE])
                .collect::<Vec<_>>(),
        }
        .says_only_what_the_tree_determines();
    }

    /// A compiled-in run names a template directory by its path under the
    /// tree's root, the root itself by the empty path, and refuses a path
    /// outside the tree; a run of the source tree names none.
    #[test]
    fn a_compiled_in_path_is_named_under_the_trees_root() {
        let under = Path::new(RUN_TIME_TREE).join("forge").join("rust");
        assert_eq!(
            compiled_in_name(RunTimeFiles::CompiledIn, &under),
            Ok(Some("forge/rust".to_string()))
        );
        assert_eq!(
            compiled_in_name(RunTimeFiles::CompiledIn, Path::new(RUN_TIME_TREE)),
            Ok(Some(String::new()))
        );
        assert!(compiled_in_name(RunTimeFiles::CompiledIn, Path::new("elsewhere/rust")).is_err());
        assert_eq!(compiled_in_name(RunTimeFiles::SourceTree, &under), Ok(None));
    }
}
