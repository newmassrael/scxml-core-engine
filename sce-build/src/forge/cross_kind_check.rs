// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// Cross-kind import graph verification.
//
// Walks the `<sce:import>` graph below a forge document, refuses a cycle
// as `validation/cross-kind-circular-dependency`, and returns every
// document the walk read — the transitive closure a build system must
// invalidate on.
//
// ⚠ WHAT THIS MODULE NO LONGER DOES, AND WHY. It also walked the
// expressions of algorithm documents and checked each `<alias>.<field>`
// against the imported kind's fields. That check ran where it could never
// be right and nowhere it was needed: in an algorithm an import's alias is
// not a value at all, so every `frame.msg_id` it accepted was refused
// right after as an undeclared name, and every `frame.msg_idd` it refused
// sent the author to fix a field of a name that still would not resolve.
// Meanwhile a procedure, where the alias IS a value, was never walked, and
// `frame.msgIdd` there generated with exit 0 (measured 2026-09-21). The
// member check now lives in the expression layer
// (`forge::expr::reject_undeclared_member`), which reads every kind's
// expressions and knows which names are records.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::forge::error::{Located, ValidationError};
use crate::forge::instance::InstanceOf;
use crate::forge::model::{ForgeImport, ForgeKind, ParsedForge};

/// Walk the `<sce:import>` graph rooted at `entry_label` (the document
/// being compiled) and reject any cycle with
/// `CrossKindCircularDependency`. DFS with a visited stack — first
/// back-edge wins (a single cycle surfaces once; pre-release accepts
/// the first-fire semantics rather than enumerating every cycle in
/// pathological cases).
///
/// The cycle path is reported in traversal order from the back-edge
/// target through the recursion frames back to the originating node,
/// e.g. `a.scxml → b.scxml → a.scxml`, each document named by the `src`
/// that reached it (the entry by its file name).
///
/// ⚠ Two things the walk once got wrong (measured 2026-09-25). The entry
/// document was not on the stack, so `a ↔ b` compiled from `a` re-read `a`
/// as an import and reported `b → a → b`. And the start of the cycle was
/// found by comparing the `src` SPELLINGS on the stack, falling back to the
/// whole stack when none matched, so a document imported as `x.scxml` and
/// again as `./x.scxml` put documents outside the cycle into its path. A
/// document is now one place on the stack, keyed by its canonical path,
/// and the entry is on it from the start whenever it is a file.
///
/// A document is its file, and an instance of a generic is the document its
/// arguments make (docs/adr/0166, D5; docs/adr/0209, D8). An import a
/// document wrote that reaches a file on the way is a cycle, whatever it
/// passes. An import an instance adds (`entry_instance` for the entry, and
/// what the read of each imported instance says of it) names a document by
/// its identity: one its importer's arguments name, or its own generic at
/// other arguments, which an arm of the generic imports. It is a cycle where
/// the document of that identity is on the way, and another document where
/// it is not, though its file is. A document is walked once per identity.
///
/// A cycle every import of which is of a seam is refused as
/// `validation/seam-below-cycle`: each seam a seam imports is below it, so
/// such a cycle is a seam below itself (docs/adr/0170, the amendment for the
/// first seam written above another, item 2).
pub(crate) fn check_imports_acyclic(
    entry_imports: &[ForgeImport],
    entry_instance: Option<&InstanceOf>,
    entry_label: &str,
    base_dir: &Path,
) -> Result<Vec<PathBuf>, Located<crate::forge::error::ForgeError>> {
    // `visited` holds the identity of each document fully processed (no
    // cycle through it); `stack` is the current DFS frontier, so a back-edge
    // into it is the cycle signal and the cycle is the stack from that
    // document on.
    let mut visited: HashSet<String> = HashSet::new();
    let mut stack: Vec<Frame> = entry_identity(entry_label, base_dir)
        .into_iter()
        .map(|(path, name)| Frame {
            identity: match entry_instance {
                Some(instance) => instance.identity.clone(),
                None => crate::forge::stdlib::identity(&path),
            },
            path,
            name,
            kind: None,
        })
        .collect();
    // Every document this walk read, in traversal order. The walk
    // already visits the transitive closure of `<sce:import>` to decide
    // acyclicity; returning what it read costs nothing and is the only
    // place in the pipeline that knows the whole set. Deriving it a
    // second time from `parsed.imports` yields the *direct* imports
    // alone, and a build told only those ships a stale artefact after a
    // grandchild edit — `codegen_depfile_content` measures exactly that.
    let mut sources: Vec<PathBuf> = Vec::new();

    /// The refusal of `imp`, written in the document labelled `doc_label`,
    /// which reaches again the document `start`th on `stack`: the stack
    /// from that document on, closed with the import that reaches it. Its
    /// imports are those that reached each document after the first, and
    /// this one.
    fn cycle(
        doc_label: &str,
        imp: &ForgeImport,
        stack: &[Frame],
        start: usize,
    ) -> Located<crate::forge::error::ForgeError> {
        let mut cycle: Vec<String> = stack[start..]
            .iter()
            .map(|frame| frame.name.clone())
            .collect();
        cycle.push(imp.src.clone());
        let of_seams = imp.kind == ForgeKind::Seam
            && stack[start + 1..]
                .iter()
                .all(|frame| frame.kind == Some(ForgeKind::Seam));
        let error = if of_seams {
            ValidationError::SeamBelowCycle { cycle }
        } else {
            ValidationError::CrossKindCircularDependency { cycle }
        };
        Located::new(error.into(), doc_label, imp.line, None)
    }

    fn dfs(
        doc_label: &str,
        imports: &[ForgeImport],
        added: &[String],
        base_dir: &Path,
        walk: &mut Walk<'_>,
    ) -> Result<(), Located<crate::forge::error::ForgeError>> {
        for imp in imports {
            let child_path = crate::forge::stdlib::resolve(base_dir, &imp.src);
            // Keyed as `confine` keys a document, so an import held in
            // memory compares as the file on disk does.
            let canonical =
                crate::confine::canonicalize(&child_path).unwrap_or_else(|_| child_path.clone());
            let by_identity = added.contains(&imp.alias);

            // An import the document wrote: the file it reaches is on the
            // way, and that is the cycle, before the document is read.
            if !by_identity {
                if let Some(start) = walk.stack.iter().position(|frame| frame.path == canonical) {
                    return Err(cycle(doc_label, imp, walk.stack, start));
                }
            }

            // Re-parse the imported document to read its own imports.
            // Read errors / parse errors flow up from the import
            // enrichment pass; here we silently treat them as "no
            // child imports" so the cycle detector does not double-
            // emit on a separately-diagnosed failure.
            let imported = crate::forge::import_source::imported(base_dir, imp);
            let identity = match &imported {
                Ok(read) => read.source.identity(),
                Err(_) => crate::forge::stdlib::identity(&child_path),
            };
            // An import an instance added: the document of its identity
            // is on the way, and that is the cycle.
            if by_identity {
                if let Some(start) = walk
                    .stack
                    .iter()
                    .position(|frame| frame.identity == identity)
                {
                    return Err(cycle(doc_label, imp, walk.stack, start));
                }
            }
            if walk.visited.contains(&identity) {
                continue;
            }
            walk.stack.push(Frame {
                path: canonical.clone(),
                identity: identity.clone(),
                name: imp.src.clone(),
                kind: Some(imp.kind),
            });

            if !matches!(
                imported,
                Err(crate::forge::import_source::ImportFailure::Unread(_))
            ) {
                // Recorded on the read, not on the edge: a prerequisite
                // is a file that was opened. An import naming a file
                // that does not exist is diagnosed by the enrichment
                // pass; listing it here would put a path nothing writes
                // into the depfile and leave the target permanently
                // dirty.
                walk.sources.push(canonical);
            }
            let (child_imports, child_added): (Vec<ForgeImport>, Vec<String>) = match imported {
                Ok(read) => (
                    read.parsed.map(|parsed| parsed.imports).unwrap_or_default(),
                    read.source.added().to_vec(),
                ),
                Err(_) => (Vec::new(), Vec::new()),
            };
            let child_base_dir = child_path
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| base_dir.to_path_buf());
            let child_doc_label = child_path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(doc_label)
                .to_string();
            dfs(
                &child_doc_label,
                &child_imports,
                &child_added,
                &child_base_dir,
                walk,
            )?;
            walk.stack.pop();
            walk.visited.insert(identity);
        }
        Ok(())
    }

    dfs(
        entry_label,
        entry_imports,
        entry_instance.map_or(&[][..], |instance| instance.added.as_slice()),
        base_dir,
        &mut Walk {
            visited: &mut visited,
            stack: &mut stack,
            sources: &mut sources,
        },
    )?;
    Ok(sources)
}

/// A document on the walk's stack: its canonical path, its identity (an
/// instance's, or that of the document at its path), the name a cycle path
/// gives it, and the kind of the import that reached it, `None` for the
/// entry.
struct Frame {
    path: PathBuf,
    identity: String,
    name: String,
    kind: Option<ForgeKind>,
}

/// What the walk carries down: the identity of each document fully
/// processed, the documents on the way, and every document read.
struct Walk<'w> {
    visited: &'w mut HashSet<String>,
    stack: &'w mut Vec<Frame>,
    sources: &'w mut Vec<PathBuf>,
}

/// The entry document's place on the import graph: its canonical path and
/// its file name, when its label names a document in the directory its
/// imports resolve against — which is where an import that comes back to it
/// resolves. The document is looked for as an import looks for one
/// (`confine::exists`, which `ImportSource::read` asks): a document a run
/// holds in memory is there as a file on disk is, and one outside the folder
/// a caller confined the generator to is not. `None` for a document given as
/// text with no such document (an in-memory label), which no import can reach
/// again.
fn entry_identity(entry_label: &str, base_dir: &Path) -> Option<(PathBuf, String)> {
    let name = Path::new(entry_label).file_name()?;
    let file = base_dir.join(name);
    if !crate::confine::exists(&file) {
        return None;
    }
    let canonical = crate::confine::canonicalize(&file).ok()?;
    Some((canonical, name.to_string_lossy().into_owned()))
}

/// Refuse a cyclic `<sce:import>` graph below `parsed`, and return every
/// forge document the walk read, sorted — the transitive closure of
/// `<sce:import>`, which callers surface as
/// [`crate::generator::GeneratedOutput::deps`] so a build system can
/// invalidate on any of them.
pub fn check(
    parsed: &ParsedForge,
    base_dir: &Path,
    label: &str,
) -> Result<Vec<PathBuf>, Located<crate::forge::error::ForgeError>> {
    let mut sources =
        check_imports_acyclic(&parsed.imports, parsed.instance.as_ref(), label, base_dir)?;
    // Deterministic and duplicate-free: a depfile that reorders between
    // runs defeats a "regenerate and expect no diff" gate as surely as a
    // changing timestamp, and a diamond import graph reaches the same
    // document by two paths.
    sources.sort();
    sources.dedup();
    Ok(sources)
}
