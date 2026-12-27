// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The profile's documents a suite reaches, read with `roxmltree`, each
//! construct named as the witness names it (docs/SCE_TEST_PROFILE.md §9.4,
//! **Constructs**; §9.5, **Input**).
//!
//! From the `test-suite`, the walk follows each `<sce:import>` of a test
//! case, a configuration, a test component, a port type, a template, an event
//! schema, an enum, a union or a codec, its `src` resolved against the
//! directory of the document that imports it, and reads each document once,
//! by its one identity whatever path reaches it. A codec the suite binds to a
//! consumer's module (`<sce:codec-binding>`, docs/adr/0102, section 1.3) is
//! not read: the consumer's module defines its record view and everything
//! the view holds, which the export does not write, and the lane holds that
//! module to the manifest (docs/SCE_TEST_PROFILE.md §9.3). A codec read is a
//! CBOR or a content-line codec, whose record view this validator derives
//! on its own ([`CodecView`]); a positional codec bound to no module is not
//! read, and says so by name. The feature model the suite imports is
//! read and not followed. A document is named by its path relative to the
//! suite's directory, `.` and `..` folded and `/` its separator. A document
//! of the standard library (`sce:std/…`) is not read: this validator carries
//! no copy of the library, and says so by name.
//!
//! A construct is a node of a document: an element by its kind and id
//! (`state 'requesting'`, `final 'failed'`, `invoke 'helper'`,
//! `sce:test-port 'sut'`), a child by its kind and its position from 1 under
//! one (`state 'requesting' / transition 1 / send 3`), and a document a rule
//! translates whole by its root, `scxml`. Its row is the row of the node's
//! start tag, in the file it is written in, with three exceptions the witness
//! states: a component's root and a feature keep none, and an element of
//! executable content takes the row of the state or the transition whose
//! block holds it.
//!
//! Beside its name, each construct keeps what the second check of §9.4 reads
//! of it ([`Detail`]), each document what its rule translates whole
//! ([`Form`]), and a test component its statechart ([`Statechart`]), which
//! the third check computes the exit and entry sets over. A suite and a test
//! component are read with their `<xi:include>`s expanded (`tree`): a
//! construct an include brings is one of the document that includes it, and
//! its row names the file it is written in. A document that holds an
//! `<sce:use>`, which the export expands too, is not read, and says so by
//! name.

mod confinement;
mod statechart;
mod tree;

#[cfg(test)]
pub(crate) use statechart::tests as statechart_tests;

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Component, Path, PathBuf};

pub use confinement::{Confinement, FOLDER};
pub use statechart::{ChartState, ChartTransition, Content, Statechart, Trigger};
pub use tree::Row;

use crate::rules::{Facts, Kind};
use crate::witness::Construct;
use crate::InputError;
use tree::Element;

/// The SCXML namespace.
pub const SCXML_NAMESPACE: &str = "http://www.w3.org/2005/07/scxml";

/// SCE's namespace, of `sce:kind`, `sce:import` and the profile's elements.
pub const SCE_NAMESPACE: &str = "http://sce.dev/ext";

/// The scheme of a document of the standard library.
const STANDARD: &str = "sce:std/";

/// Where the documents are read from, each by its name: its path relative to
/// the suite's directory.
pub trait Files {
    /// The text of the document `name`.
    fn text(&self, name: &str) -> io::Result<String>;
    /// The one identity of the document `name`, the same for every name of
    /// one document.
    fn identity(&self, name: &str) -> String;

    /// The file the `href` of an `<xi:include>` in the file `from` names:
    /// the first that is there of the one beside `from`, those in the include
    /// directories, where the include is `searched` for in them, and the one
    /// in the working directory. Here the one beside `from` alone.
    fn included(&self, from: &str, href: &str, searched: bool) -> io::Result<Included> {
        let _ = searched;
        let name = fold(&joined(directory(from), href));
        let text = self.text(&name)?;
        Ok(Included { name, text })
    }
}

/// A file an `<xi:include>` names, once read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Included {
    /// Its path relative to the suite's directory.
    pub name: String,
    pub text: String,
}

/// The documents of a directory, the suite's, read as the export reads them.
#[derive(Debug, Clone)]
pub struct Directory {
    root: PathBuf,
    include_dirs: Vec<PathBuf>,
    confinement: Confinement,
}

impl Directory {
    /// The directory `root`, with no include directory, files read where the
    /// environment lets them be ([`FOLDER`]).
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            include_dirs: Vec::new(),
            confinement: Confinement::of_the_environment(),
        }
    }

    /// This directory with the include directories `dirs`, in the order they
    /// are searched.
    #[must_use]
    pub fn searching(mut self, dirs: &[PathBuf]) -> Self {
        self.include_dirs = dirs.to_vec();
        self
    }

    /// This directory with files read where `confinement` lets them be.
    #[must_use]
    pub fn confined(mut self, confinement: Confinement) -> Self {
        self.confinement = confinement;
        self
    }

    /// The name of the file `path`: as the path is written where it leads
    /// from the suite's directory, and otherwise the way from that directory
    /// to the file, both as the file system resolves them. So it is never
    /// absolute, and says which file was read wherever it was found.
    fn name(&self, path: &Path) -> String {
        if let Ok(below) = path.strip_prefix(&self.root) {
            if below.is_relative() {
                return fold(&spelled(below));
            }
        }
        let real = |path: &Path| {
            std::fs::canonicalize(if path.as_os_str().is_empty() {
                Path::new(".")
            } else {
                path
            })
        };
        let found = path
            .file_name()
            .zip(path.parent().and_then(|parent| real(parent).ok()))
            .map(|(file, parent)| parent.join(file));
        match (real(&self.root), found) {
            (Ok(root), Some(found)) => spelled(&way(&root, &found)),
            _ => fold(&spelled(path)),
        }
    }
}

/// `path` with `/` its separator.
fn spelled(path: &Path) -> String {
    let mut text = String::new();
    for part in path.components() {
        match part {
            Component::RootDir => text.push('/'),
            other => {
                if !text.is_empty() && !text.ends_with('/') {
                    text.push('/');
                }
                text.push_str(&other.as_os_str().to_string_lossy());
            }
        }
    }
    text
}

/// The way from the directory `from` to `to`, both canonical.
fn way(from: &Path, to: &Path) -> PathBuf {
    let shared = from
        .components()
        .zip(to.components())
        .take_while(|(a, b)| a == b)
        .count();
    let mut way = PathBuf::new();
    for _ in from.components().skip(shared) {
        way.push("..");
    }
    for part in to.components().skip(shared) {
        way.push(part);
    }
    way
}

impl Files for Directory {
    fn text(&self, name: &str) -> io::Result<String> {
        self.confinement.text(&self.root.join(name))
    }

    /// The working directory is the last place looked in, as the export looks
    /// (docs/SCE_ACCEPTED_SUBSET.md §2.7).
    fn included(&self, from: &str, href: &str, searched: bool) -> io::Result<Included> {
        let including = self.root.join(from);
        let mut places = vec![including.with_file_name("").join(href)];
        if searched {
            places.extend(self.include_dirs.iter().map(|dir| dir.join(href)));
        }
        places.push(PathBuf::from(href));
        let path = places
            .into_iter()
            .find(|path| self.confinement.holds(path))
            .ok_or_else(|| io::Error::from_raw_os_error(2))?;
        Ok(Included {
            text: self.confinement.text(&path)?,
            name: self.name(&path),
        })
    }

    fn identity(&self, name: &str) -> String {
        let path = self.root.join(name);
        std::fs::canonicalize(&path)
            .unwrap_or(path)
            .display()
            .to_string()
    }
}

/// The kind of a document of the profile, its `sce:kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocumentKind {
    TestSuite,
    TestCase,
    TestConfiguration,
    TestComponent,
    TestPortType,
    TestTemplate,
    EventSchema,
    Enum,
    Union,
    Codec,
    FeatureModel,
}

impl DocumentKind {
    /// The kind `sce:kind` names, among the kinds a suite reaches.
    pub fn from_attr(text: &str) -> Option<Self> {
        Some(match text {
            "test-suite" => DocumentKind::TestSuite,
            "test-case" => DocumentKind::TestCase,
            "test-configuration" => DocumentKind::TestConfiguration,
            "test-component" => DocumentKind::TestComponent,
            "test-port-type" => DocumentKind::TestPortType,
            "test-template" => DocumentKind::TestTemplate,
            "event-schema" => DocumentKind::EventSchema,
            "enum" => DocumentKind::Enum,
            "union" => DocumentKind::Union,
            "codec" => DocumentKind::Codec,
            "feature-model" => DocumentKind::FeatureModel,
            _ => return None,
        })
    }

    /// The kind as `sce:kind` writes it.
    pub fn as_attr(self) -> &'static str {
        match self {
            DocumentKind::TestSuite => "test-suite",
            DocumentKind::TestCase => "test-case",
            DocumentKind::TestConfiguration => "test-configuration",
            DocumentKind::TestComponent => "test-component",
            DocumentKind::TestPortType => "test-port-type",
            DocumentKind::TestTemplate => "test-template",
            DocumentKind::EventSchema => "event-schema",
            DocumentKind::Enum => "enum",
            DocumentKind::Union => "union",
            DocumentKind::Codec => "codec",
            DocumentKind::FeatureModel => "feature-model",
        }
    }

    /// Whether the walk follows an import of this kind: every kind a rule
    /// reads, but the suite and its feature model.
    fn followed(self) -> bool {
        !matches!(self, DocumentKind::TestSuite | DocumentKind::FeatureModel)
    }

    /// The kind of the document's root as a construct.
    fn root(self) -> Kind {
        match self {
            DocumentKind::TestSuite => Kind::Suite,
            DocumentKind::TestCase => Kind::TestCase,
            DocumentKind::TestConfiguration => Kind::Configuration,
            DocumentKind::TestComponent => Kind::Component,
            DocumentKind::TestPortType => Kind::PortType,
            DocumentKind::TestTemplate => Kind::Template,
            DocumentKind::EventSchema
            | DocumentKind::Enum
            | DocumentKind::Union
            | DocumentKind::Codec => Kind::Types,
            DocumentKind::FeatureModel => Kind::FeatureModel,
        }
    }
}

/// A construct of a document, its kind, what the documents fix about it, and
/// what its element writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub node: String,
    /// Where it is written, where it keeps a row.
    pub row: Option<Row>,
    pub kind: Kind,
    pub facts: Facts,
    pub detail: Detail,
}

/// What the element of a construct writes that its TTCN-3 form is held to
/// (§9.4, the second check): each attribute as written, an alias as the
/// document names its import.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Detail {
    /// Nothing beyond its name and kind.
    #[default]
    Bare,
    /// An `<sce:module-parameter>`: its id, its type, and whether it writes
    /// a default.
    ModuleParameter {
        id: String,
        ty: String,
        has_default: bool,
    },
    /// An `<sce:execute>`: the alias of its test case, its guard, and
    /// whether it writes a selection.
    Execute {
        test_case: String,
        guard: Option<String>,
        requires: bool,
    },
    /// An `<sce:feature>`, by its name.
    Feature { name: String },
    /// An `<sce:test-port>` or an `<sce:system-port>`: its id and the alias of
    /// its port type.
    Port { id: String, port_type: String },
    /// An `<sce:test-timer>`: its id and its default duration.
    Timer {
        id: String,
        duration: Option<String>,
    },
    /// A `<data>` of a component: its id and its type.
    Variable { id: String, ty: Option<String> },
    /// An `<invoke>` of a PTC: its id and the document it starts.
    Invoke { id: String, src: String },
    /// A `<transition>`: the branch it is, if it is one, and whether it has a
    /// guard.
    Transition {
        trigger: Option<Trigger>,
        guarded: bool,
    },
    /// A `<send>`: its port, the alias of its template and the variables
    /// bound to the template's parameters.
    Send {
        port: String,
        template: String,
        args: Vec<String>,
    },
    /// An `<assign>`: its location.
    Assign { location: String },
    /// A `<log>`: its label, and whether it writes a value.
    Log { label: String, expr: bool },
    /// An `<sce:setverdict>`: its value, and whether it writes a reason.
    Setverdict { value: String, reason: bool },
    /// An `<sce:start-timer>`: its timer and the duration it writes, as a
    /// delay or as an expression of the module parameters.
    StartTimer {
        timer: String,
        duration: Option<String>,
        durationexpr: Option<String>,
    },
    /// An `<sce:stop-timer>`: its timer.
    StopTimer { timer: String },
}

impl Detail {
    /// The name the element declares, where it declares one.
    pub fn declared(&self) -> Option<&str> {
        match self {
            Detail::ModuleParameter { id, .. }
            | Detail::Port { id, .. }
            | Detail::Timer { id, .. }
            | Detail::Variable { id, .. }
            | Detail::Invoke { id, .. } => Some(id),
            Detail::Feature { name } => Some(name),
            Detail::Bare
            | Detail::Execute { .. }
            | Detail::Transition { .. }
            | Detail::Send { .. }
            | Detail::Assign { .. }
            | Detail::Log { .. }
            | Detail::Setverdict { .. }
            | Detail::StartTimer { .. }
            | Detail::StopTimer { .. } => None,
        }
    }
}

/// A declaration of a name and its type, as the document writes the type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Typed {
    pub name: String,
    pub ty: String,
}

/// An `<sce:map>` of a configuration, with each `<sce:map-param>` of it
/// (docs/adr/0247, D12).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Map {
    pub component: String,
    pub port: String,
    pub system_port: String,
    pub params: Vec<MapParam>,
}

/// An `<sce:map-param>`: the map parameter it gives, and what it gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MapParam {
    pub name: String,
    pub given: Given,
}

/// Where an `<sce:map-param>` reads the value it gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Given {
    /// A literal, as written.
    Value(String),
    /// The module parameter of this id.
    ModuleParameter(String),
}

/// What a document a rule translates whole writes that its TTCN-3 form is
/// held to (§9.4, the second check).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Form {
    /// Nothing beyond its kind.
    #[default]
    Bare,
    /// An event schema: its fields in declared order.
    Record(Vec<Typed>),
    /// An enum: each variant in declared order, with its number.
    Enumerated(Vec<(String, String)>),
    /// A union: the type of its tag, and each case's variant with the alias
    /// of the record it holds, where it holds one.
    Union {
        tag: String,
        cases: Vec<(String, Option<String>)>,
    },
    /// A template: its type and its formal parameters, in declared order.
    Template { ty: String, parameters: Vec<Typed> },
    /// A port type: each message and each map parameter, in document order.
    PortType {
        messages: Vec<PortMessage>,
        map_parameters: Vec<Typed>,
    },
    /// A configuration: the alias of its MTC's component, and each map.
    Configuration { mtc: String, maps: Vec<Map> },
    /// A codec a document names as a message type, as its record view reads
    /// it (docs/adr/0102, section 1.1).
    Codec(CodecView),
}

/// An `<sce:message>` of a port type: its direction, and its type as written:
/// the alias of its event schema or its codec, or `octets` with the bound of
/// its `max-size` (docs/adr/0102, amendment of 2026-12-23).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortMessage {
    pub direction: String,
    pub ty: String,
    pub max_size: Option<String>,
}

impl PortMessage {
    /// The name of the octets message type the message is of, where it is of
    /// one.
    pub fn octets(&self) -> Option<String> {
        if self.ty != "octets" {
            return None;
        }
        crate::types::octets_name(self.max_size.as_deref()?)
    }
}

/// A codec as its record view reads it (docs/adr/0102, sections 4.1 and
/// 4.3): the encoding rules, the format the document is written in, and its
/// entries in declared order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecView {
    /// `sce:encoding`: `cbor` or `content-line`.
    pub encoding: String,
    /// `sce:codec-format`.
    pub format: String,
    pub entries: Vec<CodecEntry>,
}

/// An entry of a codec's value: a `<data>` with a CBOR key or a content-line
/// property, its id, its written type, and what a content-line entry writes
/// of its lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodecEntry {
    pub id: String,
    pub ty: String,
    /// `sce:property`, of a content-line entry.
    pub property: Option<String>,
    /// `sce:param`, of a parameter of a property.
    pub param: Option<String>,
    /// Whether the property is cut at a `sce:separator`.
    pub separated: bool,
    /// `sce:repeated="true"`.
    pub repeated: bool,
    /// `sce:max-values`, as written.
    pub max_values: Option<String>,
    /// `sce:max-count`, as written.
    pub max_count: Option<String>,
}

impl CodecView {
    /// The text of the `encode` attribute of the view's record: the
    /// encoding rules and their version (docs/adr/0102, section 1.4).
    pub fn encode(&self) -> String {
        format!("sce-{}/{}", self.encoding, self.format)
    }

    /// The parameters of the property `entry` is, in declared order: a
    /// property's name is the same in either case.
    pub fn params_of<'v>(&'v self, entry: &'v CodecEntry) -> impl Iterator<Item = &'v CodecEntry> {
        self.entries
            .iter()
            .filter(move |held| held.param.is_some() && held.of_the_property(entry))
    }

    /// Whether the view holds a record of each line of the property `entry`
    /// is (docs/adr/0102, section 4.1): it is repeated, and a line holds more
    /// than its one value, a parameter or the values it is cut into.
    pub fn has_line_record(&self, entry: &CodecEntry) -> bool {
        entry.param.is_none()
            && entry.repeated
            && (entry.separated || self.params_of(entry).next().is_some())
    }
}

impl CodecEntry {
    /// Whether the entry and `other` are of one property.
    pub fn of_the_property(&self, other: &CodecEntry) -> bool {
        match (&self.property, &other.property) {
            (Some(property), Some(other)) => property.eq_ignore_ascii_case(other),
            _ => false,
        }
    }
}

/// An `<sce:import>`, and the document it names, once read.
#[derive(Debug, Clone)]
struct Import {
    kind: String,
    alias: String,
    src: String,
    target: Option<usize>,
    /// The consumer's module a codec the suite binds is defined by, which is
    /// not read.
    bound: Option<String>,
}

/// What a document says of the documents it imports, by alias.
#[derive(Debug, Clone, Default)]
struct Links {
    /// A suite: the test case each `<sce:execute>` names.
    executes: Vec<String>,
    /// A test case: its configuration.
    configuration: Option<String>,
    /// A configuration: the component of its MTC and of each PTC.
    components: Vec<String>,
    /// A component: whether it invokes a PTC.
    invokes: bool,
    /// A suite: the alias of each codec it binds to a consumer's module, and
    /// the module (`<sce:codec-binding>`).
    bindings: Vec<(String, String)>,
}

/// One document the suite reaches.
#[derive(Debug, Clone)]
pub struct Document {
    /// Its path relative to the suite's directory.
    pub name: String,
    pub kind: DocumentKind,
    pub nodes: Vec<Node>,
    /// What the document writes that its rule translates whole.
    pub form: Form,
    /// A test component's statechart.
    pub statechart: Option<Statechart>,
    /// A component: the row of each receive branch that matches with a
    /// template, at which the local the message is stored in is named.
    received: BTreeSet<Row>,
    imports: Vec<Import>,
    links: Links,
}

impl Document {
    /// The construct `node` on `row`, of `kind`; its index.
    fn push(&mut self, node: String, row: Option<&Row>, kind: Kind) -> usize {
        self.push_detailed(node, row, kind, Detail::Bare)
    }

    /// The construct `node` on `row`, of `kind`, whose element writes
    /// `detail`; its index.
    fn push_detailed(
        &mut self,
        node: String,
        row: Option<&Row>,
        kind: Kind,
        detail: Detail,
    ) -> usize {
        self.nodes.push(Node {
            node,
            row: row.cloned(),
            kind,
            facts: Facts::default(),
            detail,
        });
        self.nodes.len() - 1
    }

    /// The construct `index` names, as the witness names it.
    pub fn construct(&self, index: usize) -> Construct {
        let node = &self.nodes[index];
        Construct::new(&self.name, &node.node, node.row.as_ref())
    }

    /// The position of the node `construct` names, where it is one of the
    /// document's.
    fn position(&self, construct: &Construct) -> Option<usize> {
        self.nodes
            .iter()
            .position(|node| node.node == construct.node && construct.is_on(node.row.as_ref()))
    }

    /// Whether the component invokes a PTC.
    pub fn invokes(&self) -> bool {
        self.links.invokes
    }

    /// The state of the component's statechart whose construct is the node
    /// `node`, where it is a state.
    pub fn state(&self, node: usize) -> Option<&ChartState> {
        self.statechart
            .as_ref()?
            .states
            .iter()
            .find(|state| state.node == node)
    }

    /// The name of the octets message type the port type lists, where it is
    /// one and lists one: a port type lists a type once.
    pub fn octets(&self) -> Option<String> {
        match &self.form {
            Form::PortType { messages, .. } => messages.iter().find_map(PortMessage::octets),
            _ => None,
        }
    }

    /// Whether the document is a port type that takes octets in, which a codec
    /// may not read (docs/adr/0102, amendment of 2026-12-26): a message it
    /// lists as `in` or `inout` is of a codec it imports, or of the octets
    /// message type.
    pub fn takes_octets(&self) -> bool {
        let Form::PortType { messages, .. } = &self.form else {
            return false;
        };
        messages.iter().any(|message| {
            message.direction != "out"
                && (message.octets().is_some()
                    || self.imports.iter().any(|import| {
                        import.alias == message.ty && import.kind == DocumentKind::Codec.as_attr()
                    }))
        })
    }

    /// The document this one imports as `alias`, of `kind`, once read.
    fn target(&self, alias: &str, kind: DocumentKind) -> Option<usize> {
        self.imports
            .iter()
            .find(|import| import.alias == alias && import.kind == kind.as_attr())
            .and_then(|import| import.target)
    }
}

/// Every document a suite reaches, the suite first.
#[derive(Debug, Clone)]
pub struct Documents {
    /// The suite's document, by its name.
    pub suite: String,
    pub documents: Vec<Document>,
}

impl Documents {
    /// The documents the suite `suite`, named relative to the directory
    /// `files` reads from, reaches.
    pub fn read(files: &impl Files, suite: &str) -> Result<Self, InputError> {
        let suite = fold(suite);
        let first = read_document(files, &suite)?;
        if first.kind != DocumentKind::TestSuite {
            return Err(InputError::Document {
                document: suite,
                reason: format!(
                    "it is a {}, and an export is of a test-suite",
                    first.kind.as_attr()
                ),
            });
        }
        // docs/adr/0102, section 1.3: the codecs the suite binds, each by its
        // one identity, with the module that defines it.
        let bound: BTreeMap<String, String> = first
            .links
            .bindings
            .iter()
            .filter_map(|(alias, module)| {
                let import = first.imports.iter().find(|import| {
                    import.alias == *alias && import.kind == DocumentKind::Codec.as_attr()
                })?;
                let name = fold(&joined(directory(&suite), &import.src));
                Some((files.identity(&name), module.clone()))
            })
            .collect();
        let mut documents = vec![first];
        let mut identities = BTreeMap::from([(files.identity(&suite), 0)]);
        // The order the exporter walks in, a stack, so a document two paths
        // reach is named by the same one of them.
        let mut pending = vec![0];
        while let Some(at) = pending.pop() {
            let imports = documents[at].imports.clone();
            for (position, import) in imports.iter().enumerate() {
                let Some(kind) = DocumentKind::from_attr(&import.kind) else {
                    continue;
                };
                if !kind.followed() {
                    continue;
                }
                if kind == DocumentKind::Codec {
                    let name = fold(&joined(directory(&documents[at].name), &import.src));
                    if let Some(module) = bound.get(&files.identity(&name)) {
                        documents[at].imports[position].bound = Some(module.clone());
                        continue;
                    }
                }
                let (index, new) = reach(files, &mut documents, &mut identities, at, import, kind)?;
                documents[at].imports[position].target = Some(index);
                if new {
                    pending.push(index);
                }
            }
        }
        // The feature model, which rule E15 alone reads and the walk does
        // not follow.
        let feature_model = documents[0]
            .imports
            .iter()
            .position(|import| import.kind == DocumentKind::FeatureModel.as_attr());
        if let Some(position) = feature_model {
            let import = documents[0].imports[position].clone();
            let (index, _) = reach(
                files,
                &mut documents,
                &mut identities,
                0,
                &import,
                DocumentKind::FeatureModel,
            )?;
            documents[0].imports[position].target = Some(index);
        }
        let mut read = Self { suite, documents };
        read.settle();
        Ok(read)
    }

    /// The facts one document fixes about another: which test cases the
    /// suite executes and the configurations they run in, which components a
    /// configuration holds, and which port type declares each octets message
    /// type and the record of octets no codec reads.
    fn settle(&mut self) {
        let suite = &self.documents[0];
        let cases: BTreeSet<usize> = suite
            .links
            .executes
            .iter()
            .filter_map(|alias| suite.target(alias, DocumentKind::TestCase))
            .collect();
        let configurations: BTreeSet<usize> = cases
            .iter()
            .filter_map(|&case| {
                let case = &self.documents[case];
                case.links
                    .configuration
                    .as_deref()
                    .and_then(|alias| case.target(alias, DocumentKind::TestConfiguration))
            })
            .collect();
        let mut held = BTreeSet::new();
        for document in &self.documents {
            if document.kind != DocumentKind::TestConfiguration {
                continue;
            }
            for alias in &document.links.components {
                held.extend(document.target(alias, DocumentKind::TestComponent));
            }
        }
        let binds = !suite.links.bindings.is_empty();
        let declares: BTreeSet<usize> = self
            .documents
            .iter()
            .enumerate()
            .filter(|(_, document)| {
                self.declared_octets(document).is_some() || self.declares_unreadable(document)
            })
            .map(|(index, _)| index)
            .collect();
        for (index, document) in self.documents.iter_mut().enumerate() {
            let executed = cases.contains(&index) || configurations.contains(&index);
            let component_held = !document.links.invokes || held.contains(&index);
            for node in &mut document.nodes {
                node.facts.executed = executed;
                node.facts.held = component_held;
                node.facts.binds = index == 0 && binds;
                node.facts.declares_octets = declares.contains(&index);
            }
        }
    }

    /// The document named `name`.
    pub fn document(&self, name: &str) -> Option<&Document> {
        self.documents.iter().find(|document| document.name == name)
    }

    /// The document `from` imports as `alias`, of `kind`, once read.
    pub fn imported(&self, from: &Document, alias: &str, kind: DocumentKind) -> Option<&Document> {
        from.target(alias, kind)
            .and_then(|index| self.documents.get(index))
    }

    /// The consumer's modules the suite binds a codec message type to, each
    /// once, in the order of their names: the modules the behaviour module
    /// imports (E16).
    pub fn bound_modules(&self) -> Vec<String> {
        let modules: BTreeSet<&str> = self.documents[0]
            .links
            .bindings
            .iter()
            .map(|(_, module)| module.as_str())
            .collect();
        modules.into_iter().map(str::to_string).collect()
    }

    /// The unit name of the record `from` names a message by under `alias`:
    /// an event schema's, or the record view of a codec (docs/adr/0102,
    /// section 1.1), which travels under the codec's unit name whether the
    /// codec is read or bound to a consumer's module.
    pub fn record_name(&self, from: &Document, alias: &str) -> Option<String> {
        if let Some(schema) = self.imported(from, alias, DocumentKind::EventSchema) {
            return Some(crate::form::unit(schema));
        }
        let import = from
            .imports
            .iter()
            .find(|import| import.alias == alias && import.kind == DocumentKind::Codec.as_attr())?;
        match (import.target, &import.bound) {
            (Some(index), _) => self.documents.get(index).map(crate::form::unit),
            (None, Some(_)) => Some(crate::unit_name(crate::stem(&import.src))),
            (None, None) => None,
        }
    }

    /// The name of the octets message type the types module declares for
    /// `document` (docs/adr/0102, amendment of 2026-12-23): the one it lists,
    /// where it is the first port type, by its unit name, that lists it.
    /// `None` for every other document.
    pub fn declared_octets(&self, document: &Document) -> Option<String> {
        let name = document.octets()?;
        let first = self
            .documents
            .iter()
            .filter(|listing| listing.octets().as_ref() == Some(&name))
            .min_by_key(|listing| (crate::form::unit(listing), listing.name.as_str()))?;
        (first.name == document.name).then_some(name)
    }

    /// Whether `document` is the port type the types module declares the record
    /// of octets no codec reads for (docs/adr/0102, amendment of 2026-12-26):
    /// the first, by its unit name, that takes octets in.
    pub fn declares_unreadable(&self, document: &Document) -> bool {
        self.documents
            .iter()
            .filter(|taking| taking.takes_octets())
            .min_by_key(|taking| (crate::form::unit(taking), taking.name.as_str()))
            .is_some_and(|first| first.name == document.name)
    }

    /// Whether a port type the suite reaches lists the octets message type
    /// `name`.
    pub fn lists_octets(&self, name: &str) -> bool {
        self.documents
            .iter()
            .any(|document| document.octets().as_deref() == Some(name))
    }

    /// Whether a system port of a configuration the suite reaches carries
    /// the octets message type `name`.
    pub fn octets_carried_by_a_system_port(&self, name: &str) -> bool {
        self.system_port_types()
            .any(|port_type| port_type.octets().as_deref() == Some(name))
    }

    /// Whether a system port of a configuration the suite reaches carries
    /// the message type whose record is `document`'s: the types whose codec
    /// functions the types module declares (docs/adr/0102, section 1.4).
    pub fn carried_by_a_system_port(&self, document: &Document) -> bool {
        self.system_port_types().any(|port_type| {
            let Form::PortType { messages, .. } = &port_type.form else {
                return false;
            };
            messages.iter().any(|message| {
                [DocumentKind::EventSchema, DocumentKind::Codec]
                    .into_iter()
                    .filter_map(|kind| self.imported(port_type, &message.ty, kind))
                    .any(|carried| carried.name == document.name)
            })
        })
    }

    /// The port type of each system port of each configuration the suite
    /// reaches.
    fn system_port_types(&self) -> impl Iterator<Item = &Document> {
        self.documents
            .iter()
            .filter(|configuration| configuration.kind == DocumentKind::TestConfiguration)
            .flat_map(move |configuration| {
                configuration
                    .nodes
                    .iter()
                    .filter_map(move |node| match &node.detail {
                        Detail::Port { port_type, .. } if node.kind == Kind::SystemPort => {
                            self.imported(configuration, port_type, DocumentKind::TestPortType)
                        }
                        _ => None,
                    })
            })
    }

    /// The configurations that hold `component` as their MTC or a PTC.
    pub fn configurations_holding(&self, component: &Document) -> Vec<&Document> {
        self.documents
            .iter()
            .filter(|document| document.kind == DocumentKind::TestConfiguration)
            .filter(|configuration| {
                configuration.links.components.iter().any(|alias| {
                    self.imported(configuration, alias, DocumentKind::TestComponent)
                        .is_some_and(|held| held.name == component.name)
                })
            })
            .collect()
    }

    /// The document of `construct` and the position of its node, where the
    /// documents hold it as a node of their own.
    pub fn node(&self, construct: &Construct) -> Option<(&Document, usize)> {
        let document = self.document(&construct.document)?;
        Some((document, document.position(construct)?))
    }

    /// The kind of `construct`, where the documents hold it.
    pub fn kind_of(&self, construct: &Construct) -> Option<Kind> {
        if let Some((document, index)) = self.node(construct) {
            return Some(document.nodes[index].kind);
        }
        self.holds(construct).then_some(Kind::Received)
    }

    /// The configuration the test case `case` runs in.
    pub fn configuration_of(&self, case: &Document) -> Option<&Document> {
        let alias = case.links.configuration.as_deref()?;
        self.imported(case, alias, DocumentKind::TestConfiguration)
    }

    /// Whether the documents hold `construct`: its document is one the suite
    /// reaches, and the node is one of it on the row the construct names.
    /// The local a receive branch stores its message in is named after the
    /// record, on the row of a receive branch that matches with a template.
    pub fn holds(&self, construct: &Construct) -> bool {
        let Some(document) = self.document(&construct.document) else {
            return false;
        };
        if document.position(construct).is_some() {
            return true;
        }
        document.kind == DocumentKind::TestComponent
            && construct
                .node
                .strip_prefix("received ")
                .is_some_and(is_identifier)
            && document
                .received
                .iter()
                .any(|row| construct.is_on(Some(row)))
    }
}

/// Whether `name` is a TTCN-3 identifier.
fn is_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The document `import`, of `kind`, that the document `from` names: its
/// index, and whether it is read for the first time.
fn reach(
    files: &impl Files,
    documents: &mut Vec<Document>,
    identities: &mut BTreeMap<String, usize>,
    from: usize,
    import: &Import,
    kind: DocumentKind,
) -> Result<(usize, bool), InputError> {
    if import.src.starts_with(STANDARD) {
        return Err(InputError::Document {
            document: documents[from].name.clone(),
            reason: format!(
                "it imports '{}', a document of the standard library, which this validator does \
                 not read",
                import.src
            ),
        });
    }
    let name = fold(&joined(directory(&documents[from].name), &import.src));
    let identity = files.identity(&name);
    if let Some(&index) = identities.get(&identity) {
        return Ok((index, false));
    }
    let document = read_document(files, &name)?;
    if document.kind != kind {
        return Err(InputError::Document {
            document: name,
            reason: format!(
                "it is a {}, and '{}' imports it as a {}",
                document.kind.as_attr(),
                documents[from].name,
                kind.as_attr()
            ),
        });
    }
    documents.push(document);
    identities.insert(identity, documents.len() - 1);
    Ok((documents.len() - 1, true))
}

/// `name` with each `.` dropped and each `..` folded into the segment before
/// it, where there is one to fold it into; `/` its separator.
pub fn fold(name: &str) -> String {
    let rooted = name.starts_with('/');
    let mut parts: Vec<&str> = Vec::new();
    for part in name.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if parts.last().is_some_and(|last| *last != "..") {
                    parts.pop();
                } else if !rooted {
                    parts.push("..");
                }
            }
            other => parts.push(other),
        }
    }
    let joined = parts.join("/");
    if rooted {
        format!("/{joined}")
    } else {
        joined
    }
}

/// The directory of the document `name`: all of it before its last `/`.
fn directory(name: &str) -> &str {
    name.rfind('/').map_or("", |at| &name[..at])
}

/// `src` read from the directory `directory`.
fn joined(directory: &str, src: &str) -> String {
    if directory.is_empty() || src.starts_with('/') {
        src.to_string()
    } else {
        format!("{directory}/{src}")
    }
}

/// The children of `element` that are the element `local` of `namespace`.
fn children<'e>(element: &'e Element, namespace: &str, local: &str) -> Vec<&'e Element> {
    element
        .children()
        .filter(|child| child.is(namespace, local))
        .collect()
}

/// The value of `element`'s attribute `name`, trimmed, where it is written.
fn attribute(element: &Element, name: &str) -> Option<String> {
    element
        .attribute(None, name)
        .map(|value| value.trim().to_string())
}

/// The value of `element`'s attribute `name` as it is written, empty where
/// it is not.
fn as_written(element: &Element, name: &str) -> String {
    element
        .attribute(None, name)
        .unwrap_or_default()
        .to_string()
}

/// The value of `element`'s `sce:` attribute `local`, trimmed, where it is
/// written.
fn sce_attribute(element: &Element, local: &str) -> Option<String> {
    element
        .attribute(Some(SCE_NAMESPACE), local)
        .map(|value| value.trim().to_string())
}

/// The document `name`, read and its constructs named.
fn read_document(files: &impl Files, name: &str) -> Result<Document, InputError> {
    let root = &tree::read(files, name)?;
    let written = sce_attribute(root, "kind").ok_or_else(|| InputError::Document {
        document: name.to_string(),
        reason: "it declares no sce:kind: a statechart, which no rule of section 9.2 translates"
            .to_string(),
    })?;
    let kind = DocumentKind::from_attr(&written).ok_or_else(|| InputError::Document {
        document: name.to_string(),
        reason: format!("its sce:kind '{written}' is no kind a suite reaches"),
    })?;
    let imports = children(root, SCE_NAMESPACE, "import")
        .iter()
        .map(|import| Import {
            kind: attribute(import, "kind").unwrap_or_default(),
            alias: attribute(import, "as").unwrap_or_default(),
            src: as_written(import, "src"),
            target: None,
            bound: None,
        })
        .collect();
    let mut document = Document {
        name: name.to_string(),
        kind,
        nodes: Vec::new(),
        form: Form::Bare,
        statechart: None,
        received: BTreeSet::new(),
        imports,
        links: Links::default(),
    };
    if kind == DocumentKind::Codec {
        let encoding = sce_attribute(root, "encoding").unwrap_or_default();
        if !matches!(encoding.as_str(), "cbor" | "content-line") {
            return Err(InputError::Document {
                document: name.to_string(),
                reason: format!(
                    "it is a codec of the encoding '{}', named as a message type and bound to no \
                     consumer's module, and this validator derives the record view of a CBOR or a \
                     content-line codec alone: the types module writes no other until step 8 of \
                     docs/adr/0102",
                    if encoding.is_empty() {
                        "positional"
                    } else {
                        encoding.as_str()
                    }
                ),
            });
        }
    }
    if kind == DocumentKind::TestComponent {
        document.statechart = Some(statechart::read(root, &mut document)?);
    } else {
        profile_document(root, &mut document);
    }
    Ok(document)
}

/// The `<data>` children of `element`'s `<datamodel>`s.
fn data_children(element: &Element) -> Vec<&Element> {
    children(element, SCXML_NAMESPACE, "datamodel")
        .into_iter()
        .flat_map(|model| children(model, SCXML_NAMESPACE, "data"))
        .collect()
}

/// `data`, a `<data>`, as the name and the `sce:type` it declares.
fn typed(data: &Element) -> Typed {
    Typed {
        name: attribute(data, "id").unwrap_or_default(),
        ty: sce_attribute(data, "type").unwrap_or_default(),
    }
}

/// `param`, an `<sce:map-param>`, as the parameter it names and the one place
/// it reads its value (docs/SCE_TEST_PROFILE.md §11.6).
fn map_param(param: &Element) -> MapParam {
    MapParam {
        name: attribute(param, "name").unwrap_or_default(),
        given: match attribute(param, "module-parameter") {
            Some(id) => Given::ModuleParameter(id),
            // Not trimmed: a text's spaces are its characters.
            None => Given::Value(as_written(param, "value")),
        },
    }
}

/// What a document a rule translates whole writes, by its kind: an event
/// schema's fields are the `<data>` of its data model; a template's formal
/// parameters the `<data sce:direction="in">` with no `expr` of its (§11.4).
fn form(root: &Element, kind: DocumentKind) -> Form {
    match kind {
        DocumentKind::EventSchema => {
            Form::Record(data_children(root).into_iter().map(typed).collect())
        }
        DocumentKind::Enum => Form::Enumerated(
            data_children(root)
                .into_iter()
                .flat_map(|data| children(data, SCE_NAMESPACE, "variant"))
                .map(|variant| {
                    (
                        attribute(variant, "name").unwrap_or_default(),
                        attribute(variant, "value").unwrap_or_default(),
                    )
                })
                .collect(),
        ),
        DocumentKind::Union => {
            let data = data_children(root);
            let tag = data
                .iter()
                .find(|data| sce_attribute(data, "type").is_some());
            Form::Union {
                tag: tag
                    .and_then(|data| sce_attribute(data, "type"))
                    .unwrap_or_default(),
                cases: tag
                    .map(|data| children(data, SCE_NAMESPACE, "case"))
                    .unwrap_or_default()
                    .iter()
                    .map(|case| {
                        (
                            attribute(case, "variant").unwrap_or_default(),
                            attribute(case, "record").filter(|record| !record.is_empty()),
                        )
                    })
                    .collect(),
            }
        }
        DocumentKind::Codec => Form::Codec(CodecView {
            encoding: sce_attribute(root, "encoding").unwrap_or_default(),
            format: sce_attribute(root, "codec-format").unwrap_or_default(),
            entries: data_children(root)
                .iter()
                .filter(|data| {
                    sce_attribute(data, "key").is_some()
                        || sce_attribute(data, "property").is_some()
                })
                .map(|data| CodecEntry {
                    id: attribute(data, "id").unwrap_or_default(),
                    ty: sce_attribute(data, "type").unwrap_or_default(),
                    property: sce_attribute(data, "property"),
                    param: sce_attribute(data, "param"),
                    separated: sce_attribute(data, "separator").is_some(),
                    repeated: sce_attribute(data, "repeated").as_deref() == Some("true"),
                    max_values: sce_attribute(data, "max-values"),
                    max_count: sce_attribute(data, "max-count"),
                })
                .collect(),
        }),
        DocumentKind::TestTemplate => Form::Template {
            ty: sce_attribute(root, "type").unwrap_or_default(),
            parameters: data_children(root)
                .into_iter()
                .filter(|data| {
                    sce_attribute(data, "direction").as_deref() == Some("in")
                        && data.attribute(None, "expr").is_none()
                })
                .map(typed)
                .collect(),
        },
        DocumentKind::TestPortType => Form::PortType {
            messages: children(root, SCE_NAMESPACE, "message")
                .iter()
                .map(|message| PortMessage {
                    direction: attribute(message, "direction").unwrap_or_default(),
                    ty: attribute(message, "type").unwrap_or_default(),
                    max_size: attribute(message, "max-size"),
                })
                .collect(),
            map_parameters: children(root, SCE_NAMESPACE, "map-parameter")
                .iter()
                .map(|parameter| Typed {
                    name: attribute(parameter, "id").unwrap_or_default(),
                    ty: attribute(parameter, "type").unwrap_or_default(),
                })
                .collect(),
        },
        DocumentKind::TestConfiguration => Form::Configuration {
            mtc: children(root, SCE_NAMESPACE, "mtc")
                .first()
                .and_then(|mtc| attribute(mtc, "type"))
                .unwrap_or_default(),
            maps: children(root, SCE_NAMESPACE, "map")
                .iter()
                .map(|map| Map {
                    component: attribute(map, "component").unwrap_or_default(),
                    port: attribute(map, "port").unwrap_or_default(),
                    system_port: attribute(map, "system-port").unwrap_or_default(),
                    params: children(map, SCE_NAMESPACE, "map-param")
                        .into_iter()
                        .map(map_param)
                        .collect(),
                })
                .collect(),
        },
        _ => Form::Bare,
    }
}

/// The constructs of a document of the profile that is no component: its
/// root, and the module parameters and executes of a suite, the features of
/// a feature model and the system ports of a configuration.
fn profile_document(root: &Element, document: &mut Document) {
    document.push("scxml".to_string(), Some(root.row()), document.kind.root());
    document.form = form(root, document.kind);
    match document.kind {
        DocumentKind::TestSuite => {
            for parameter in children(root, SCE_NAMESPACE, "module-parameter") {
                let id = attribute(parameter, "id").unwrap_or_default();
                let ty = attribute(parameter, "type").unwrap_or_default();
                let has_default = attribute(parameter, "value").is_some();
                document.push_detailed(
                    format!("sce:module-parameter '{id}'"),
                    Some(parameter.row()),
                    Kind::ModuleParameter,
                    Detail::ModuleParameter {
                        id,
                        ty,
                        has_default,
                    },
                );
            }
            for execute in children(root, SCE_NAMESPACE, "execute") {
                let test_case = attribute(execute, "test-case").unwrap_or_default();
                document.push_detailed(
                    format!("sce:execute '{test_case}'"),
                    Some(execute.row()),
                    Kind::Execute,
                    Detail::Execute {
                        test_case: test_case.clone(),
                        guard: attribute(execute, "guard"),
                        requires: attribute(execute, "requires").is_some(),
                    },
                );
                document.links.executes.push(test_case);
            }
            for binding in children(root, SCE_NAMESPACE, "codec-binding") {
                document.links.bindings.push((
                    attribute(binding, "type").unwrap_or_default(),
                    attribute(binding, "ttcn3-module").unwrap_or_default(),
                ));
            }
        }
        DocumentKind::FeatureModel => {
            for feature in children(root, SCE_NAMESPACE, "feature") {
                let name = attribute(feature, "name").unwrap_or_default();
                document.push_detailed(
                    format!("sce:feature '{name}'"),
                    None,
                    Kind::Feature,
                    Detail::Feature { name },
                );
            }
        }
        DocumentKind::TestConfiguration => {
            for port in children(root, SCE_NAMESPACE, "system-port") {
                let id = attribute(port, "id").unwrap_or_default();
                let port_type = attribute(port, "type").unwrap_or_default();
                document.push_detailed(
                    format!("sce:system-port '{id}'"),
                    Some(port.row()),
                    Kind::SystemPort,
                    Detail::Port { id, port_type },
                );
            }
            for local in ["mtc", "ptc"] {
                for component in children(root, SCE_NAMESPACE, local) {
                    document
                        .links
                        .components
                        .extend(attribute(component, "type"));
                }
            }
        }
        DocumentKind::TestCase => {
            document.links.configuration = sce_attribute(root, "configuration");
        }
        _ => {}
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::rules::Rule;

    /// Documents held in memory, each by its name, its identity its folded
    /// name.
    pub(crate) struct Memory<T: AsRef<str>>(pub(crate) BTreeMap<&'static str, T>);

    impl<T: AsRef<str>> Files for Memory<T> {
        fn text(&self, name: &str) -> io::Result<String> {
            self.0
                .get(name)
                .map(|text| text.as_ref().to_string())
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, name.to_string()))
        }

        fn identity(&self, name: &str) -> String {
            fold(name)
        }
    }

    #[test]
    fn a_name_is_folded() {
        assert_eq!(fold("a/../b.scxml"), "b.scxml");
        assert_eq!(fold("./parts/./c.scxml"), "parts/c.scxml");
        assert_eq!(fold("../x/../../y.scxml"), "../../y.scxml");
        assert_eq!(fold("/r/../s.scxml"), "/s.scxml");
        assert_eq!(
            fold(&joined(directory("parts/a.scxml"), "../b.scxml")),
            "b.scxml"
        );
        assert_eq!(joined(directory("a.scxml"), "b.scxml"), "b.scxml");
    }

    const SUITE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="test-suite" name="s">
  <sce:import kind="feature-model" src="parts/features.scxml" as="Features"/>
  <sce:import kind="test-case" src="parts/case.scxml" as="Case"/>
  <sce:import kind="test-case" src="parts/idle.scxml" as="Idle"/>
  <sce:module-parameter id="limit" type="uint32" value="5"/>
  <sce:execute test-case="Case"/>
</scxml>"#;

    const FEATURES: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="feature-model" name="f">
  <sce:feature name="fast"/>
</scxml>"#;

    const CASE: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="test-case" name="case"
       sce:configuration="Config">
  <sce:import kind="test-configuration" src="../config.scxml" as="Config"/>
</scxml>"#;

    const IDLE: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="test-case" name="idle"
       sce:configuration="Config">
  <sce:import kind="test-configuration" src="./../config.scxml" as="Config"/>
</scxml>"#;

    const CONFIG: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="test-configuration" name="config">
  <sce:import kind="test-port-type" src="port.scxml" as="Port"/>
  <sce:system-port id="sut" type="Port"/>
</scxml>"#;

    const PORT: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="test-port-type" name="port"/>"#;

    fn memory() -> Memory<&'static str> {
        Memory(BTreeMap::from([
            ("s.scxml", SUITE),
            ("parts/features.scxml", FEATURES),
            ("parts/case.scxml", CASE),
            ("parts/idle.scxml", IDLE),
            ("config.scxml", CONFIG),
            ("port.scxml", PORT),
        ]))
    }

    fn construct(document: &str, node: &str, line: Option<u32>) -> Construct {
        Construct {
            document: document.to_string(),
            node: node.to_string(),
            line,
            file: None,
        }
    }

    /// The walk reads each document once by its folded name, names its
    /// constructs, and fixes which test case and configuration the suite
    /// executes.
    #[test]
    fn the_documents_a_suite_reaches_are_read_once_each() {
        let documents = Documents::read(&memory(), "s.scxml").expect("documents");
        let names: Vec<&str> = documents
            .documents
            .iter()
            .map(|document| document.name.as_str())
            .collect();
        assert_eq!(
            names,
            [
                "s.scxml",
                "parts/case.scxml",
                "parts/idle.scxml",
                "config.scxml",
                "port.scxml",
                "parts/features.scxml"
            ]
        );
        assert!(documents.holds(&construct("s.scxml", "scxml", Some(2))));
        assert!(documents.holds(&construct(
            "s.scxml",
            "sce:module-parameter 'limit'",
            Some(8)
        )));
        assert!(documents.holds(&construct("s.scxml", "sce:execute 'Case'", Some(9))));
        assert!(documents.holds(&construct(
            "parts/features.scxml",
            "sce:feature 'fast'",
            None
        )));
        assert!(!documents.holds(&construct("s.scxml", "scxml", Some(3))));
        assert!(!documents.holds(&construct("other.scxml", "scxml", Some(2))));

        let required = |name: &str, node: &str| -> Vec<Rule> {
            let document = documents.document(name).expect("the document");
            let node = document
                .nodes
                .iter()
                .find(|n| n.node == node)
                .expect("the node");
            crate::rules::required(node.kind, &node.facts)
        };
        assert_eq!(required("s.scxml", "scxml"), [Rule::E1, Rule::E15]);
        assert_eq!(required("parts/case.scxml", "scxml"), [Rule::E14]);
        assert!(required("parts/idle.scxml", "scxml").is_empty());
        assert_eq!(
            required("config.scxml", "sce:system-port 'sut'"),
            [Rule::E14]
        );
        assert_eq!(required("port.scxml", "scxml"), [Rule::E3]);
        assert!(required("parts/features.scxml", "scxml").is_empty());
    }

    /// A document of the standard library, and one of another kind than its
    /// import says, are not read, and say so by name.
    #[test]
    fn a_document_the_validator_does_not_read_is_named() {
        let mut files = memory();
        files.0.insert(
            "config.scxml",
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
               sce:kind="test-configuration">
  <sce:import kind="test-port-type" src="sce:std/test/port.scxml" as="Port"/>
</scxml>"#,
        );
        assert!(matches!(
            Documents::read(&files, "s.scxml"),
            Err(InputError::Document { document, .. }) if document == "config.scxml"
        ));
        let mut files = memory();
        files.0.insert(
            "port.scxml",
            r#"<scxml xmlns:sce="http://sce.dev/ext" sce:kind="enum"/>"#,
        );
        assert!(matches!(
            Documents::read(&files, "s.scxml"),
            Err(InputError::Document { document, .. }) if document == "port.scxml"
        ));
    }

    /// A document that is no suite and no test component holds no
    /// `<xi:include>`, which the export refuses there, and none holds an
    /// `<sce:use>`: each is refused by name.
    #[test]
    fn a_document_whose_includes_the_export_does_not_expand_is_refused_by_name() {
        for (written, named) in [
            (
                r#"<xi:include xmlns:xi="http://www.w3.org/2001/XInclude" href="part.xml"/>"#,
                "<xi:include>",
            ),
            (r#"<sce:use template="part.xml"/>"#, "<sce:use>"),
        ] {
            let config = CONFIG.replace(
                "  <sce:system-port",
                &format!("  {written}\n  <sce:system-port"),
            );
            let mut files = Memory(
                memory()
                    .0
                    .into_iter()
                    .map(|(name, text)| (name, text.to_string()))
                    .collect(),
            );
            files.0.insert("config.scxml", config);
            let refused = Documents::read(&files, "s.scxml");
            assert!(
                matches!(&refused, Err(InputError::Document { document, reason })
                    if document == "config.scxml" && reason.contains(named)),
                "{named}: {refused:?}"
            );
        }
    }
}
