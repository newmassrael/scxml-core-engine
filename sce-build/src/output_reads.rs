// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! What each output of a generation is generated from (ADR 0094 section 4).
//!
//! A unit is generated from the documents its own references name: its
//! document and, for an instance (docs/adr/0166, D6), every document its
//! arguments name ([`unit_seeds`]). `generate` heads every file of a unit by
//! the input closure of those documents, and binds that closure's digest into
//! what carries one (a declared transition table or function, a payload
//! schema).
//!
//! A document set compiled jointly (`orchestrate`, and `check` over a set)
//! reads more for one member's output: what it resolves across the other
//! members. That is the document of another machine of the deployment, which
//! the deployment's mutations of a statechart's machine and its transport read
//! ([`crate::DocumentReading`], recorded in a [`DocumentReads`]), and the
//! facts a forge member is generated under that only the set holds
//! (`SetFacts`): the element a bounded collection, a queue or a broadcast
//! log names, found by name among the members, and the statecharts a link's
//! listener role is judged by. Each output keeps those reads, so its header
//! names its own documents and the members it read, and
//! an edit to a member moves no header of an output that did not read it.
//!
//! The reads are recorded by construction, not by audit. A statechart of the
//! set reaches another machine's document only through its own
//! [`crate::DocumentReading`], whose two readers record what they hand out. A
//! forge member is compiled under a view of the set's facts
//! (`SetFacts::options_for`) that holds only the facts keyed by the members
//! its own closure reaches, each kept with the members it was read from, so a
//! fact it can consult is a fact recorded for it.
//!
//! What the set compile reads and writes into no output is not recorded. The
//! cross-document validators that only refuse (an `<sce:on-sample link>` or an
//! `<sce:outbox ref>` naming no member, a link's pool and framer references,
//! an element no member is named for, the deployment's links, listener roles,
//! event schemas and queue sizes, a send to a parent no member is) end the run
//! or let it go on unchanged, and the warnings of an event no machine takes go
//! to the run's notices: no output's bytes depend on what they read.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::forge::stdlib;
use crate::forge::type_param::Arguments;
use crate::import_closure::WalkOptions;
use crate::{
    BoundedCollectionResolution, BroadcastLogResolution, ForgeCompileOptions, QueueResolution,
    SetInstance,
};

/// The documents a unit is generated from by its own references: `document`,
/// then every document the `arguments` it is generated under name, since an
/// instance is made of what its importer passes it (docs/adr/0166, D5 and D6).
/// A document generated as it is written, given no arguments, names itself
/// alone.
///
/// The one answer to the question on every route: `generate` heads a unit's
/// files by the closure of these documents, `generate --with-imports` each
/// unit it reaches, and a document set each of its outputs
/// ([`set_unit_seeds`]), before it adds what the set compile read for it. So a unit two routes write carries one header.
pub fn unit_seeds(document: &Path, arguments: &Arguments) -> Vec<PathBuf> {
    std::iter::once(document.to_path_buf())
        .chain(arguments.named_documents())
        .collect()
}

/// The seeds ([`unit_seeds`]) of every unit a document set's compile
/// generates, each list once: each statechart, each forge document and each
/// instance the set imports (docs/adr/0166, D6). What a caller that binds each
/// unit its own digest ([`ForgeCompileOptions::unit_digests`]) computes a
/// digest for.
pub fn set_unit_seeds(
    scxml_files: &[&Path],
    forge_files: &[&Path],
    instances: &[SetInstance],
) -> BTreeSet<Vec<PathBuf>> {
    let written = Arguments::default();
    scxml_files
        .iter()
        .chain(forge_files)
        .map(|document| unit_seeds(document, &written))
        .chain(
            instances
                .iter()
                .map(|instance| unit_seeds(&instance.generic, &instance.arguments)),
        )
        .collect()
}

/// The documents of other machines one output's compile read through a
/// [`crate::DocumentReading`], each by the path it was asked under, once.
#[derive(Debug, Default)]
pub struct DocumentReads(RefCell<BTreeSet<PathBuf>>);

impl DocumentReads {
    /// Record that the compile read the document `path` names.
    pub(crate) fn record(&self, path: &Path) {
        self.0.borrow_mut().insert(path.to_path_buf());
    }

    /// Every document recorded, sorted.
    pub fn documents(&self) -> Vec<PathBuf> {
        self.0.borrow().iter().cloned().collect()
    }
}

/// The documents an output of a document set is generated from: its unit's
/// `seeds` ([`unit_seeds`]), then each document of `read` that the closure
/// of those seeds does not already hold, once (ADR 0094 section 4).
///
/// A read inside the unit's own closure moves the header already, so it adds
/// no `source:` line, and an output that read nothing outside its own closure
/// carries the header `generate` gives its unit alone.
pub(crate) fn generated_from(
    seeds: Vec<PathBuf>,
    read: impl IntoIterator<Item = PathBuf>,
    include_dirs: &[PathBuf],
) -> Vec<PathBuf> {
    let mut held = reached(&seeds, include_dirs);
    let mut documents = seeds;
    for document in read {
        if held.insert(stdlib::identity(&document)) {
            documents.push(document);
        }
    }
    documents
}

/// The identity ([`stdlib::identity`]) of every file the generation of
/// `seeds` reads, the seeds among them ([`crate::import_closure::reads`]),
/// walked as a set compile reads its members: through `include_dirs`, with no
/// input root.
fn reached(seeds: &[PathBuf], include_dirs: &[PathBuf]) -> BTreeSet<String> {
    let walk = WalkOptions {
        include_dirs,
        input_root: None,
    };
    crate::import_closure::reads(seeds, walk)
        .iter()
        .map(|path| stdlib::identity(path.as_path()))
        .collect()
}

/// A forge member of a document set: where it was read from, the name the
/// set knows it by, and the element it names when it holds one (a bounded
/// collection, a queue, a broadcast log).
struct Member {
    path: PathBuf,
    identity: String,
    name: String,
    element: Option<String>,
}

/// What a document set's compile resolves across its members for the forge
/// documents it generates, which a member's own document does not give, each
/// fact kept with the members it was read from.
///
/// A fact is keyed by the name of the member it is about (a collection's, a
/// queue's or a log's resolution, a link's listener role) or by the snake name
/// of an element (whether a backend prints it from its plan, whether it has an
/// owned mirror). A family the set resolved nothing of is `None`, and a
/// member is then compiled under what its caller gave, as it was before the
/// set compile resolved anything.
#[derive(Default)]
pub(crate) struct SetFacts {
    pub(crate) bounded_collection_resolutions: Option<HashMap<String, BoundedCollectionResolution>>,
    pub(crate) queue_resolutions: Option<HashMap<String, QueueResolution>>,
    pub(crate) broadcast_log_resolutions: Option<HashMap<String, BroadcastLogResolution>>,
    pub(crate) listener_links: Option<BTreeSet<String>>,
    pub(crate) element_type_cpp_printed: Option<HashSet<String>>,
    pub(crate) element_type_swift_printed: Option<HashSet<String>>,
    pub(crate) element_type_python_printed: Option<HashSet<String>>,
    pub(crate) element_type_c11_printed: Option<HashSet<String>>,
    pub(crate) element_type_go_printed: Option<HashSet<String>>,
    pub(crate) element_type_owned_mirrors: Option<HashMap<String, bool>>,
    members: Vec<Member>,
    /// The documents each fact keyed by a member's name was read from.
    read_by_name: BTreeMap<String, BTreeSet<PathBuf>>,
    /// The documents each fact keyed by an element's snake name was read from.
    read_by_element: BTreeMap<String, BTreeSet<PathBuf>>,
}

impl SetFacts {
    /// Take in the forge member read from `path`, named `name`, holding the
    /// element `element` when it holds one.
    pub(crate) fn member(&mut self, path: &Path, name: &str, element: Option<&str>) {
        self.members.push(Member {
            path: path.to_path_buf(),
            identity: stdlib::identity(path),
            name: name.to_string(),
            element: element.map(str::to_string),
        });
    }

    /// The path of the member named `name`, as the set was given it.
    pub(crate) fn document_named(&self, name: &str) -> Option<PathBuf> {
        self.members
            .iter()
            .find(|member| member.name == name)
            .map(|member| member.path.clone())
    }

    /// Record that a fact about the member named `name` was read from
    /// `document`.
    pub(crate) fn read_for_name(&mut self, name: &str, document: &Path) {
        self.read_by_name
            .entry(name.to_string())
            .or_default()
            .insert(document.to_path_buf());
    }

    /// Record that a fact about the element whose snake name is `element` was
    /// read from `document`.
    pub(crate) fn read_for_element(&mut self, element: &str, document: &Path) {
        self.read_by_element
            .entry(element.to_string())
            .or_default()
            .insert(document.to_path_buf());
    }

    /// `base`, the options the set's caller gave, with the digest the unit
    /// generated from `seeds` binds ([`ForgeCompileOptions::unit_digest`]) and
    /// each family of facts the set resolved narrowed to the facts that unit
    /// can consult, and every document those facts were read from added to
    /// `read`.
    ///
    /// A unit consults a fact about a member its own closure reaches (itself,
    /// a collection it imports) or about the element such a member names, and
    /// no other: a renderer looks a fact up by the name of the document it
    /// renders, or of a document that document imports. So the view holds the
    /// facts keyed by the names and the elements of the members inside the
    /// closure of `seeds`, and no lookup can answer from a fact that was not
    /// recorded for the unit. Each family keeps the shape the set gave it: one
    /// the set resolved is `Some` here too, however few of its facts are kept.
    pub(crate) fn options_for(
        &self,
        base: &ForgeCompileOptions,
        seeds: &[PathBuf],
        read: &mut BTreeSet<PathBuf>,
    ) -> ForgeCompileOptions {
        let reached = reached(seeds, &base.include_dirs);
        let mut names: BTreeSet<String> = BTreeSet::new();
        let mut elements: BTreeSet<String> = BTreeSet::new();
        for member in self
            .members
            .iter()
            .filter(|member| reached.contains(&member.identity))
        {
            names.insert(member.name.clone());
            elements.insert(snake(&member.name));
            if let Some(element) = &member.element {
                elements.insert(snake(element));
            }
        }
        for (keys, by) in [
            (&names, &self.read_by_name),
            (&elements, &self.read_by_element),
        ] {
            for documents in keys.iter().filter_map(|key| by.get(key)) {
                read.extend(documents.iter().cloned());
            }
        }
        let mut view = base.clone();
        view.source_hash = base.unit_digest(seeds).map(str::to_string);
        if let Some(facts) = &self.bounded_collection_resolutions {
            view.bounded_collection_resolutions = Some(keyed(facts, &names));
        }
        if let Some(facts) = &self.queue_resolutions {
            view.queue_resolutions = Some(keyed(facts, &names));
        }
        if let Some(facts) = &self.broadcast_log_resolutions {
            view.broadcast_log_resolutions = Some(keyed(facts, &names));
        }
        if let Some(facts) = &self.listener_links {
            view.listener_links = Some(listed(facts, &names));
        }
        for (facts, field) in [
            (
                &self.element_type_cpp_printed,
                &mut view.element_type_cpp_printed,
            ),
            (
                &self.element_type_swift_printed,
                &mut view.element_type_swift_printed,
            ),
            (
                &self.element_type_python_printed,
                &mut view.element_type_python_printed,
            ),
            (
                &self.element_type_c11_printed,
                &mut view.element_type_c11_printed,
            ),
            (
                &self.element_type_go_printed,
                &mut view.element_type_go_printed,
            ),
        ] {
            if let Some(facts) = facts {
                *field = Some(listed(facts, &elements));
            }
        }
        if let Some(facts) = &self.element_type_owned_mirrors {
            view.element_type_owned_mirrors = Some(keyed(facts, &elements));
        }
        view
    }
}

/// The snake name of a member or an element, as the facts about elements are
/// keyed.
fn snake(name: &str) -> String {
    crate::filters::to_snake_case(name.to_string())
}

/// The facts of `facts` keyed by one of `keys`.
fn keyed<V: Clone>(facts: &HashMap<String, V>, keys: &BTreeSet<String>) -> HashMap<String, V> {
    facts
        .iter()
        .filter(|(key, _)| keys.contains(*key))
        .map(|(key, fact)| (key.clone(), fact.clone()))
        .collect()
}

/// The names of `facts` that are among `keys`.
fn listed<'a, C: FromIterator<String>>(
    facts: impl IntoIterator<Item = &'a String>,
    keys: &BTreeSet<String>,
) -> C {
    facts
        .into_iter()
        .filter(|name| keys.contains(*name))
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const SCXML_HEAD: &str =
        r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext""#;

    fn write(dir: &Path, file: &str, text: &str) -> PathBuf {
        let path = dir.join(file);
        fs::write(&path, text).expect("write a document");
        path
    }

    /// A bounded collection named `table` holding the element `entry`, which
    /// the walk reads beside it.
    fn collection() -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{SCXML_HEAD} \
             sce:kind=\"bounded-collection\" name=\"table\" version=\"1.0\">\n  \
             <sce:element-type>entry</sce:element-type>\n  \
             <sce:capacity const=\"8\"/>\n</scxml>\n"
        )
    }

    /// A codec named `name` with one field.
    fn codec(name: &str) -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{SCXML_HEAD} sce:kind=\"codec\" \
             name=\"{name}\" version=\"1.0\">\n  <datamodel>\n    <sce:field \
             id=\"callback_id\" sce:type=\"uint32\" sce:byte=\"4\" sce:bit-size=\"32\"/>\n  \
             </datamodel>\n</scxml>\n"
        )
    }

    /// A document generated as it is written names itself alone, as
    /// `generate` heads it. Red if the seeds drop the document or add to it.
    #[test]
    fn a_document_generated_as_written_is_generated_from_itself_alone() {
        let seeds = unit_seeds(Path::new("dir/machine.scxml"), &Arguments::default());
        assert_eq!(seeds, [PathBuf::from("dir/machine.scxml")]);
    }

    /// A member read for an output is named once beside the unit's documents,
    /// and a member the unit's own closure already holds is not named: its
    /// edit moves the header already. Red if `generated_from` names every
    /// read, or drops one outside the closure.
    #[test]
    fn a_read_outside_the_closure_is_named_once_and_one_inside_is_not() {
        let dir = tempfile::tempdir().expect("temp dir");
        let table = write(dir.path(), "table.scxml", &collection());
        let entry = write(dir.path(), "entry.scxml", &codec("entry"));
        let other = write(dir.path(), "other.scxml", &codec("other"));
        let from = generated_from(
            vec![table.clone()],
            [entry, other.clone(), other.clone()],
            &[],
        );
        assert_eq!(from, [table, other]);
    }

    /// A forge member is compiled under the facts of the members its closure
    /// reaches and no other, and every document those facts were read from is
    /// recorded for it; a family the set resolved nothing of is left as the
    /// caller gave it, and the unit binds its own digest. Red if the view
    /// keeps a fact about a member the unit does not reach, or records none.
    #[test]
    fn a_member_is_compiled_under_the_facts_its_closure_reaches_and_records_them() {
        let dir = tempfile::tempdir().expect("temp dir");
        let table = write(dir.path(), "table.scxml", &collection());
        let entry = write(dir.path(), "entry.scxml", &codec("entry"));
        let other = write(dir.path(), "other.scxml", &codec("other"));
        let mut facts = SetFacts::default();
        facts.member(&table, "table", Some("entry"));
        facts.member(&entry, "entry", None);
        facts.member(&other, "other", None);
        facts.read_for_element("entry", &entry);
        facts.read_for_element("other", &other);
        facts.element_type_owned_mirrors = Some(HashMap::from([
            ("entry".to_string(), true),
            ("other".to_string(), false),
        ]));
        facts.element_type_cpp_printed =
            Some(HashSet::from(["entry".to_string(), "other".to_string()]));
        let mut base = ForgeCompileOptions::default();
        let digest = "ab".repeat(32);
        base.unit_digests
            .insert(vec![table.clone()], digest.clone());

        let mut read = BTreeSet::new();
        let view = facts.options_for(&base, std::slice::from_ref(&table), &mut read);
        assert_eq!(
            view.element_type_owned_mirrors,
            Some(HashMap::from([("entry".to_string(), true)]))
        );
        assert_eq!(
            view.element_type_cpp_printed,
            Some(HashSet::from(["entry".to_string()]))
        );
        assert_eq!(view.element_type_go_printed, None);
        assert_eq!(read, BTreeSet::from([entry]));
        assert_eq!(view.source_hash, Some(digest));
    }
}
