// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The names the templates and the runtimes write into a generated type, read
//! off their text.
//!
//! A variable of a document must be spellable in every backend, so a
//! generation for one language asks for the names of all seven. They are a
//! function of the templates and of four runtime sources, all compiled in, and
//! reading them was most of what a small generation cost (docs/adr/0097,
//! amendment of 2026-12-26). So the build script reads them, once for a
//! generator, and writes them out as a [`TemplateNamesTable`], which
//! `reader_names` answers from.
//!
//! The build script compiles this file by its path, with `language.rs` and
//! `template_lexing.rs`, so it names nothing else of the crate. The scans a
//! rendered file is read by ([`scan_code`], [`unqualified_type_names`]) are here
//! as well, so that a template and what it renders are read by one rule.

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;
use std::sync::{LazyLock, OnceLock};

use regex::Regex;

use super::language::Language;
use super::template_lexing::{classify, classify_template, set_bindings, Class, Syntax};

/// What a type already defines: exact names, and the prefixes of names it
/// builds from document ids (`history_<state>`, `on_entry_<state>`), which a
/// reader spelled with that prefix could meet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reserved {
    pub names: BTreeSet<String>,
    pub prefixes: BTreeSet<String>,
    /// Names built from the machine's own name — a C++ constructor is
    /// `<machine>()` and `<machine>Policy()` — kept as the suffix after it.
    pub machine_suffixes: BTreeSet<String>,
}

impl Reserved {
    /// Whether `name` is taken on a type generated for `machine`.
    pub fn covers(&self, name: &str, machine: &str) -> bool {
        self.names.contains(name)
            || self
                .prefixes
                .iter()
                .any(|p| name.len() > p.len() && name.starts_with(p.as_str()))
            || name
                .strip_prefix(machine)
                .is_some_and(|suffix| self.machine_suffixes.contains(suffix))
    }

    /// Collect every match of `pattern`'s group 1 in `text`. A match
    /// followed directly by a template expression is the fixed half of a
    /// name built from the document, and is kept as a prefix.
    pub(crate) fn scrape(&mut self, text: &str, pattern: &Regex) {
        for caps in pattern.captures_iter(text) {
            let m = caps
                .get(1)
                .expect("reserved-member patterns capture group 1");
            let name = m.as_str().trim_start_matches("r#");
            if text[m.end()..].starts_with("{{") {
                self.prefixes.insert(name.to_string());
            } else {
                self.names.insert(name.to_string());
            }
        }
    }
}

/// The runtime type each backend's generated machine extends or implements,
/// whose members a reader would hide or duplicate, by the path of its source
/// under the workspace root.
pub const RUST_RUNTIME_POLICY: &str = "backends/rust/runtime/src/policy.rs";
pub const KOTLIN_RUNTIME_ENGINE: &str =
    "backends/kotlin/runtime/src/commonMain/kotlin/com/sce/runtime/StateMachineEngine.kt";
pub const PYTHON_RUNTIME_POLICY: &str = "backends/python/runtime/sce_runtime/policy.py";
pub const CPP_RUNTIME_ENGINE: &str = "sce/include/static/StaticExecutionEngine.h";

/// What the names are read off.
pub struct Sources<'a> {
    /// Every template of the tree, by its path under the tree's root.
    pub templates: &'a [(&'a str, &'a str)],
    /// The text of [`RUST_RUNTIME_POLICY`].
    pub rust_policy: &'a str,
    /// The text of [`KOTLIN_RUNTIME_ENGINE`].
    pub kotlin_engine: &'a str,
    /// The text of [`PYTHON_RUNTIME_POLICY`].
    pub python_policy: &'a str,
    /// The text of [`CPP_RUNTIME_ENGINE`].
    pub cpp_engine: &'a str,
}

/// The names the templates and the runtimes write.
#[derive(Debug, PartialEq, Eq)]
pub struct TemplateNames {
    /// The members of each backend's generated type that its templates and its
    /// runtime spell, by the backend's canonical name.
    pub members: BTreeMap<&'static str, Reserved>,
    /// The type names each C-family backend's templates write unqualified, by
    /// the backend's canonical name.
    pub c_type_names: BTreeMap<&'static str, BTreeSet<String>>,
    /// The properties of a generated Kotlin machine, its engine's among them.
    pub kotlin_properties: BTreeSet<String>,
    /// The functions of a generated Rust policy.
    pub rust_policy_methods: Reserved,
    /// The fields of a generated Rust policy.
    pub rust_policy_fields: Reserved,
}

/// [`TemplateNames`] as the build script writes it into the generator.
pub struct TemplateNamesTable {
    pub members: &'static [(&'static str, ReservedTable)],
    pub c_type_names: &'static [(&'static str, &'static [&'static str])],
    pub kotlin_properties: &'static [&'static str],
    pub rust_policy_methods: ReservedTable,
    pub rust_policy_fields: ReservedTable,
}

/// [`Reserved`] as the build script writes it into the generator.
pub struct ReservedTable {
    pub names: &'static [&'static str],
    pub prefixes: &'static [&'static str],
    pub machine_suffixes: &'static [&'static str],
}

/// The names of a row of a table.
pub fn set_of(row: &[&str]) -> BTreeSet<String> {
    row.iter().map(|name| name.to_string()).collect()
}

impl ReservedTable {
    pub fn read(&self) -> Reserved {
        Reserved {
            names: set_of(self.names),
            prefixes: set_of(self.prefixes),
            machine_suffixes: set_of(self.machine_suffixes),
        }
    }
}

impl TemplateNames {
    /// Read the names off `sources`.
    pub fn read(sources: &Sources) -> TemplateNames {
        let codes = Codes::default();
        let rust = codes.of_own_templates(sources, Language::Rust);
        TemplateNames {
            members: Language::ALL
                .iter()
                .map(|&language| {
                    (
                        language.canonical_name(),
                        members(sources, &codes, language),
                    )
                })
                .collect(),
            c_type_names: [Language::C11, Language::Cpp]
                .into_iter()
                .map(|language| {
                    (
                        language.canonical_name(),
                        c_type_names(sources, &codes, language),
                    )
                })
                .collect(),
            kotlin_properties: kotlin_properties(sources, &codes),
            rust_policy_methods: rust_policy_methods(sources, &rust),
            rust_policy_fields: rust_policy_fields(&rust),
        }
    }

    /// The item of [`TemplateNamesTable`] that holds these names, as the
    /// build script writes it.
    pub fn to_item(&self) -> String {
        fn row<'a>(names: impl IntoIterator<Item = &'a String>) -> String {
            format!("&{:?}", names.into_iter().collect::<Vec<_>>())
        }
        fn reserved(reserved: &Reserved) -> String {
            format!(
                "ReservedTable {{ names: {}, prefixes: {}, machine_suffixes: {} }}",
                row(&reserved.names),
                row(&reserved.prefixes),
                row(&reserved.machine_suffixes)
            )
        }
        let members: Vec<String> = self
            .members
            .iter()
            .map(|(language, held)| format!("({language:?}, {})", reserved(held)))
            .collect();
        let c_type_names: Vec<String> = self
            .c_type_names
            .iter()
            .map(|(language, names)| format!("({language:?}, {})", row(names)))
            .collect();
        format!(
            "static TEMPLATE_NAMES: TemplateNamesTable = TemplateNamesTable {{\n\
             members: &[\n{}],\n\
             c_type_names: &[\n{}],\n\
             kotlin_properties: {},\n\
             rust_policy_methods: {},\n\
             rust_policy_fields: {},\n\
             }};\n",
            members.join(",\n"),
            c_type_names.join(",\n"),
            row(&self.kotlin_properties),
            reserved(&self.rust_policy_methods),
            reserved(&self.rust_policy_fields),
        )
    }
}

/// Each template as its code alone ([`code_only`]), read once however many of
/// the scans ask for it.
#[derive(Default)]
struct Codes(RefCell<HashMap<(String, Syntax), Rc<str>>>);

impl Codes {
    fn of(&self, path: &str, template: &str, syntax: Syntax) -> Rc<str> {
        self.0
            .borrow_mut()
            .entry((path.to_string(), syntax))
            .or_insert_with(|| Rc::from(code_only(template, &classify_template(template, syntax))))
            .clone()
    }

    /// The code of each of `language`'s own templates.
    fn of_own_templates(&self, sources: &Sources, language: Language) -> Vec<Rc<str>> {
        let syntax = Syntax::of_language(language);
        own_templates(sources.templates, language)
            .map(|(path, template)| self.of(path, template, syntax))
            .collect()
    }
}

/// The template that writes a C++ machine's policy, by its path under the tree's root.
pub const CPP_POLICY_TEMPLATE: &str = "state_machine.jinja2";

/// The ids a `<sce:context>` may not take, lowercased: each whose alias
/// `<Id>Type` the text `policy` of [`CPP_POLICY_TEMPLATE`] declares itself.
///
/// `using\s+([A-Z][A-Za-z0-9_]*)Type\s*=` reads only literal
/// identifier aliases. Jinja2 expressions such as
/// `using {{ ctx.id | capitalize }}Type = ...` begin with `{`, which
/// does not match the leading `[A-Z]`, so per-context aliases that
/// come from user SCXML are excluded automatically. Conditional
/// template blocks (`{% if ... %}using FooType = ...{% endif %}`)
/// are still visible in the source — reserving a future-enabled
/// alias's id from day one is the correct behaviour.
pub fn context_ids_reserved_by(policy: &str) -> BTreeSet<String> {
    regex(r"using\s+([A-Z][A-Za-z0-9_]*)Type\s*=")
        .captures_iter(policy)
        .map(|alias| alias[1].to_ascii_lowercase())
        .collect()
}

/// The template that renders `language`'s transition function, named as that
/// language's templates address it (`template_registry::embedded_templates_for`).
///
/// Every one of them writes a file of its own whose names live in a scope of
/// their own, never in the machine's type, so its names are not read as the
/// machine's members.
pub fn transition_function_template(language: Language) -> &'static str {
    match language {
        Language::Rust => "transition_function.rs.jinja2",
        Language::Cpp => "transition_function.jinja2",
        Language::C11 => "c/transition_function.h.jinja2",
        Language::Go => "transition_function.go.jinja2",
        Language::Kotlin => "transition_function.kt.jinja2",
        Language::Python => "transition_function.py.jinja2",
        Language::Swift => "transition_function.swift.jinja2",
    }
}

/// The templates of `templates` a backend's generated type is emitted from —
/// the backend's own directory, each by its path under the tree's root.
///
/// The transition function's template is not one of them: it writes a file of
/// its own whose names live in a module, package or namespace of their own, so
/// its `size` or `transition` is no member a reader could hide. Read as the
/// machine's, it refused C++ the published `size` a document declared. C11's
/// one namespace is held apart by the prefix `reader_names::reserved` adds
/// instead.
fn own_templates<'a>(
    templates: &'a [(&'a str, &'a str)],
    language: Language,
) -> impl Iterator<Item = (&'a str, &'a str)> {
    let scope = language.template_subdir();
    let transition_function = transition_function_template(language);
    templates.iter().copied().filter(move |&(path, _)| {
        // Named as the backend's templates address it.
        let name = if scope.is_empty() {
            path
        } else {
            match path.strip_prefix(scope).and_then(|p| p.strip_prefix('/')) {
                Some(name) => name,
                None => return false,
            }
        };
        let own = match language {
            // Both load the whole tree; C++ owns the root files and C11 `c/`.
            Language::Cpp => !name.contains('/'),
            Language::C11 => name.starts_with("c/"),
            Language::Rust
            | Language::Kotlin
            | Language::Go
            | Language::Python
            | Language::Swift => true,
        };
        own && name != transition_function
    })
}

/// `source` with every comment and literal blanked, so a scan for member
/// names reads definitions and not the prose explaining them. Template tags
/// are code, and stay: C11's names are spelled through them.
pub fn code_only(source: &str, classes: &[Class]) -> String {
    source
        .chars()
        .zip(classes)
        .map(|(c, class)| match class {
            Class::Code => c,
            _ if c == '\n' => '\n',
            _ => ' ',
        })
        .collect()
}

pub(crate) fn regex(pattern: &str) -> Regex {
    Regex::new(pattern).expect("reserved-member patterns are fixed and must compile")
}

/// What a member definition looks like in each backend's source — a
/// function, and a field where the language keeps fields in one namespace
/// with methods. Deliberately loose: a name reserved that the type does not
/// carry costs one reader for an unusual variable name, while a member
/// missed is generated code that does not compile.
///
/// C11 is absent: its names are free functions and typedefs spelled with the
/// machine's symbol prefix, which `scan_template` and
/// `reader_names::rendered_members` each build from what they are reading.
fn member_patterns(language: Language) -> &'static [Regex] {
    static PATTERNS: [OnceLock<Vec<Regex>>; Language::ALL.len()] =
        [const { OnceLock::new() }; Language::ALL.len()];
    PATTERNS[language as usize].get_or_init(|| match language {
        Language::Rust => vec![regex(r"\bfn\s+((?:r#)?[A-Za-z_][A-Za-z0-9_]*)")],
        // A definition, a declaration or a call: every unqualified name
        // followed by `(` that is not reached through `.`, `->` or `::`,
        // and every name ending in `_`, which is how the policy spells its
        // data members.
        Language::Cpp => vec![
            regex(r"(?:^|[^.:>A-Za-z0-9_])([A-Za-z_][A-Za-z0-9_]*)\s*\("),
            regex(r"\b([A-Za-z][A-Za-z0-9]*(?:_[A-Za-z0-9]+)*_)(?:[^A-Za-z0-9_]|\{\{)"),
        ],
        Language::Kotlin => vec![regex(r"\bfun\s+(?:<[^>]*>\s*)?([A-Za-z_][A-Za-z0-9_]*)")],
        // Methods, and the properties of the policy class. Swift keeps a type's
        // properties and methods in one namespace, and the class body is written
        // at one indent, so a `var` or `let` at that indent is a member, where one
        // deeper is a local.
        Language::Swift => vec![
            regex(r"\bfunc\s+(?:<[^>]*>\s*)?`?([A-Za-z_][A-Za-z0-9_]*)"),
            regex(
                r"(?m)^    (?:(?:public|private|fileprivate|internal|final|static|lazy)\s+)*(?:var|let)\s+`?([A-Za-z_][A-Za-z0-9_]*)",
            ),
        ],
        // Methods; the policy struct's fields are read from its body alone
        // (`GO_POLICY_FIELD`), because a package-level constant shares no
        // namespace with a method and the same line shape declares one.
        Language::Go => vec![regex(r"func\s*\([^)]*\)\s*([A-Z][A-Za-z0-9_]*)")],
        // Methods, and instance attributes, which shadow a method of the
        // same name. An attribute a template builds from the document
        // (`self._invoke_starts_{{ invoke_info.field_suffix }}: int = 0`, one
        // per invoke) is matched through its template tags, so its fixed half
        // is kept as a prefix as a method's is.
        Language::Python => vec![
            regex(r"\bdef\s+([A-Za-z_][A-Za-z0-9_]*)"),
            regex(
                r"\bself\.([A-Za-z_][A-Za-z0-9_]*)(?:\{\{[^}]*\}\}[A-Za-z0-9_]*)*\s*(?::[^=\n]*)?=",
            ),
        ],
        Language::C11 => Vec::new(),
    })
}

/// The body of each Go policy struct in `code` — rendered, or in a template
/// whose type name is `{{ machine_name }}Policy` — and a field line inside
/// one.
static GO_POLICY_STRUCT: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"(?s)type\s+(?:\{\{[^}]*\}\}|[A-Za-z0-9_])*Policy\s+struct\s*\{(.*?)\n\}")
});
static GO_POLICY_FIELD: LazyLock<Regex> =
    LazyLock::new(|| regex(r"(?m)^\s+([A-Z][A-Za-z0-9_]*)\s+[\[\]*A-Za-z]"));

/// Scan `code` for the members `language`'s patterns name, and — for Go —
/// the fields of every policy struct in it.
pub(crate) fn scan_code(language: Language, code: &str, into: &mut Reserved) {
    for pattern in member_patterns(language) {
        into.scrape(code, pattern);
    }
    if language == Language::Go {
        for body in GO_POLICY_STRUCT.captures_iter(code) {
            into.scrape(&body[1], &GO_POLICY_FIELD);
        }
    }
}

/// A C tag, the name after `struct`, `union` or `enum`, is in a name space of
/// its own (C11 6.2.3), apart from the ordinary identifiers a reader function
/// is one of: `struct m_links` and a reader `m_links` are two names, while the
/// typedef `m_links_t` is one a reader meets. A tag is spelled through template
/// tags in a template and as a plain name once rendered, and both are blanked.
static C_TAG: LazyLock<Regex> =
    LazyLock::new(|| regex(r"\b(struct|union|enum)\s+(?:\{\{[^}]*\}\}|[A-Za-z0-9_])+"));

/// `code` with the name each C tag declares or refers to removed, keeping the
/// keyword, so a C11 scan reads the ordinary identifiers alone.
pub(crate) fn without_c_tags(code: &str) -> Cow<'_, str> {
    C_TAG.replace_all(code, "$1")
}

/// Scan one template of `language`'s, `code` its code alone, for the names
/// its generated type carries.
pub(crate) fn scan_template(language: Language, template: &str, code: &str, into: &mut Reserved) {
    match language {
        Language::C11 => {
            // `<prefix><machine>_<name>`, spelled either as the two tags or
            // through a `{% set %}` binding of them (`_t` in microstep).
            let mut spellings = vec![r"csym_prefix\s*\}\}\{\{\s*model\.name".to_string()];
            let lines: Vec<&str> = template.lines().collect();
            for binding in set_bindings(&lines) {
                if binding.value.contains("csym_prefix") && binding.value.contains("model.name") {
                    spellings.push(regex::escape(&binding.name));
                }
            }
            let pattern = regex(&format!(
                r"\{{\{{\s*(?:{})\s*\}}\}}_([A-Za-z0-9_]+)",
                spellings.join("|")
            ));
            into.scrape(&without_c_tags(code), &pattern);
        }
        Language::Cpp => {
            scan_code(language, code, into);
            // `<machine>()` and `<machine>Policy()` — constructors, named by
            // the document.
            static MACHINE_MEMBER: LazyLock<Regex> =
                LazyLock::new(|| regex(r"\{\{\s*model\.name\s*\}\}([A-Za-z0-9_]*)\s*\("));
            for caps in MACHINE_MEMBER.captures_iter(code) {
                into.machine_suffixes.insert(caps[1].to_string());
            }
        }
        Language::Kotlin => {
            scan_code(language, code, into);
            // A dispatch or a table the Kotlin templates write through
            // `kotlin/dispatch.kt.jinja2` is split into parts named
            // `<name>Part<n>`, so a call names members its own text does not
            // spell: a literal name reserves `<name>Part`, and a name the call
            // builds from the document (`"<name>" ~ …`) its fixed half, as a
            // function spelled through a template tag does.
            static BOUNDED_CALL: LazyLock<Regex> = LazyLock::new(|| {
                regex(r#"\bbounded_(?:when|map)\(\s*"([A-Za-z_][A-Za-z0-9_]*)"(\s*~)?"#)
            });
            for caps in BOUNDED_CALL.captures_iter(code) {
                let name = &caps[1];
                if caps.get(2).is_some() {
                    into.prefixes.insert(name.to_string());
                } else {
                    into.prefixes.insert(format!("{name}Part"));
                }
            }
        }
        Language::Rust | Language::Go | Language::Python | Language::Swift => {
            scan_code(language, code, into)
        }
    }
}

/// The members a generated type of `language` inherits from its runtime, the
/// half of its members no template spells.
fn scan_runtime(sources: &Sources, language: Language, reserved: &mut Reserved) {
    let runtime = match language {
        Language::Rust => sources.rust_policy,
        Language::Kotlin => sources.kotlin_engine,
        Language::Python => sources.python_policy,
        Language::Cpp => sources.cpp_engine,
        // Go's policy fields are read from its templates (`GO_POLICY_STRUCT`),
        // C11 spells its names through the template tags, and Swift has no
        // runtime type for a machine to extend yet.
        Language::Go | Language::C11 | Language::Swift => return,
    };
    let code = code_only(runtime, &classify(runtime, Syntax::of_language(language)));
    scan_code(language, &code, reserved);
}

/// The members of `language`'s generated type that its templates and its
/// runtime spell.
fn members(sources: &Sources, codes: &Codes, language: Language) -> Reserved {
    let syntax = Syntax::of_language(language);
    let mut members = Reserved::default();
    for (path, template) in own_templates(sources.templates, language) {
        scan_template(
            language,
            template,
            &codes.of(path, template, syntax),
            &mut members,
        );
    }
    scan_runtime(sources, language, &mut members);
    members
}

/// The character a template tag is blanked to before a template is read for
/// the type names it writes: no identifier holds it, and a
/// name beside it is built from the document, through the tag.
const TEMPLATE_TAG: char = '\u{1}';

/// Every name of the shape a C type name has (a letter first, `_t` last:
/// `size_t`, `irq_state_t`) that `code` writes where a scope's ordinary
/// identifiers are looked up, which is where a variable, a parameter or a
/// member of the same name would be found in its place. A name after `.`,
/// `->` or `::` is a member or is qualified, and a name before `::` is looked
/// up among namespaces and types alone, so none of them is one. A name beside
/// [`TEMPLATE_TAG`] is built from the document, and a name beginning `sce_` is
/// the runtime's, in the space docs/adr/0213 D13 refuses a document's name.
pub(crate) fn unqualified_type_names(code: &str, into: &mut BTreeSet<String>) {
    static WORD: LazyLock<Regex> = LazyLock::new(|| regex(r"[A-Za-z_][A-Za-z0-9_]*"));
    for found in WORD.find_iter(code) {
        let name = found.as_str();
        let shaped = name.len() > 2
            && name.ends_with("_t")
            && name.starts_with(|c: char| c.is_ascii_alphabetic());
        if !shaped || name.to_ascii_lowercase().starts_with("sce_") {
            continue;
        }
        let before = &code[..found.start()];
        let after = &code[found.end()..];
        let qualified_or_built = before.ends_with('.')
            || before.ends_with("->")
            || before.ends_with("::")
            || before.ends_with(TEMPLATE_TAG)
            || after.starts_with("::")
            || after.starts_with(TEMPLATE_TAG);
        if !qualified_or_built {
            into.insert(name.to_string());
        }
    }
}

/// Whether the template `name` (its path under the template tree) writes
/// `language`'s code: C11's machine and forge templates, its mesh router's and
/// its shared macros, and C++'s, whose machine templates are the tree's root
/// files and its action templates.
fn writes_c_family(language: Language, name: &str) -> bool {
    match language {
        Language::C11 => {
            name.starts_with("c/")
                || name.starts_with("forge/c/")
                || name.starts_with("mesh_router/c/")
                || name.starts_with("_macros/c_")
        }
        Language::Cpp => {
            !name.contains('/')
                || name.starts_with("forge/cpp/")
                || name.starts_with("mesh/cpp/")
                || name.starts_with("_macros/cpp_")
                || name.starts_with("actions/")
        }
        Language::Rust | Language::Kotlin | Language::Go | Language::Python | Language::Swift => {
            false
        }
    }
}

/// The type names the templates that write `language`'s code write
/// unqualified, their comments, literals and tags blanked
/// ([`unqualified_type_names`]).
fn c_type_names(sources: &Sources, codes: &Codes, language: Language) -> BTreeSet<String> {
    static TAG: LazyLock<Regex> = LazyLock::new(|| regex(r"(?s)\{\{.*?\}\}|\{%.*?%\}|\{#.*?#\}"));
    let syntax = Syntax::of_language(language);
    let blank = TEMPLATE_TAG.to_string();
    let mut names = BTreeSet::new();
    for &(path, template) in sources.templates {
        if !writes_c_family(language, path) {
            continue;
        }
        let code = codes.of(path, template, syntax);
        let code = TAG.replace_all(&code, blank.as_str());
        unqualified_type_names(&without_c_tags(&code), &mut names);
    }
    names
}

/// The properties a generated Kotlin machine holds: the ones the engine it
/// extends declares for a subclass to see, and the ones its own templates
/// write into the class.
fn kotlin_properties(sources: &Sources, codes: &Codes) -> BTreeSet<String> {
    // A member of the class body: indented one level, `val` or `var`, after
    // modifiers. The engine's `private` ones are not a subclass's to meet and
    // are left out by not being among the modifiers; the template's are
    // members of the generated class itself, so they count.
    let inherited = regex(
        r"(?m)^    (?:(?:open|protected|internal|public|override|lateinit|abstract|final)\s+)*(?:val|var)\s+([A-Za-z_][A-Za-z0-9_]*)\b",
    );
    let own = regex(
        r"(?m)^    (?:(?:private|open|protected|internal|public|override|lateinit|final)\s+)*(?:val|var)\s+([A-Za-z_][A-Za-z0-9_]*)\b",
    );
    let mut held = BTreeSet::new();
    // The engine's file opens with other declarations, whose constructor
    // parameters are written the way a member is; the class is the last of it.
    let engine = sources
        .kotlin_engine
        .find("abstract class StateMachineEngine")
        .map(|at| &sources.kotlin_engine[at..])
        .expect("the Kotlin runtime declares StateMachineEngine");
    let code = code_only(engine, &classify(engine, Syntax::Kotlin));
    for caps in inherited.captures_iter(&code) {
        held.insert(caps[1].to_string());
    }
    for code in codes.of_own_templates(sources, Language::Kotlin) {
        for caps in own.captures_iter(&code) {
            held.insert(caps[1].to_string());
        }
    }
    held
}

/// A block of a Rust template that declares a type's functions: an `impl` or
/// a `trait`, from its header to the brace that closes it at the left margin,
/// which a template may write after the tag that ends a loop. Group 1 is the
/// keyword, group 2 the rest of the header and group 3 the body.
static RUST_TYPE_BLOCK: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?ms)^(?:pub(?:\([a-z]+\))? )?(?:unsafe )?(impl|trait)\b(.*?)\{\n(.*?)^(?:\{%[^%\n]*%\})?\}",
    )
});

/// The header of a [`RUST_TYPE_BLOCK`] whose type is the policy,
/// `{{ machine_name }}Policy` with the generics it is used with or none. An
/// `impl` for the engine of a policy names the policy inside the engine's own
/// brackets, and is not one.
static RUST_POLICY_HEADER: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?:\{\{\s*machine_name\s*\}\}|\b[A-Za-z0-9_]*)Policy(?:\{\{\s*policy_generics_use\s*\}\}|<[^<>\n]*>)?\s*$",
    )
});

/// A function written at an indent, which in a template with no block of its
/// own is a function of the block the template is included into.
static RUST_INDENTED_FN: LazyLock<Regex> =
    LazyLock::new(|| regex(r"(?m)^[ \t]+[^\n]*?\bfn\s+((?:r#)?[A-Za-z_][A-Za-z0-9_]*)"));

/// The body of the Rust policy struct in a template, and a field line inside
/// one.
static RUST_POLICY_STRUCT: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?ms)^pub struct (?:\{\{[^}]*\}\}|[A-Za-z0-9_])*Policy(?:\{\{[^}]*\}\}|<[^<>\n]*>)?\s*\{\n(.*?)^\}",
    )
});
static RUST_POLICY_FIELD: LazyLock<Regex> = LazyLock::new(|| {
    regex(r"(?m)^[ \t]+(?:pub(?:\([a-z]+\))?\s+)?([a-z_][a-z0-9_]*)(?:\{\{[^}]*\}\})?\s*:")
});

/// `code`, a Rust template with its comments and literals blanked, split into
/// the bodies of the blocks that declare the policy's functions and the text
/// outside every block.
fn rust_policy_blocks(code: &str) -> (Vec<&str>, String) {
    let mut bodies = Vec::new();
    let mut outside = String::new();
    let mut last = 0;
    for block in RUST_TYPE_BLOCK.captures_iter(code) {
        let (Some(whole), Some(header), Some(body)) = (block.get(0), block.get(2), block.get(3))
        else {
            continue;
        };
        outside.push_str(&code[last..whole.start()]);
        last = whole.end();
        if &block[1] == "impl" && RUST_POLICY_HEADER.is_match(header.as_str()) {
            bodies.push(body.as_str());
        }
    }
    outside.push_str(&code[last..]);
    (bodies, outside)
}

/// The functions of a generated Rust policy, read off `codes`, the code of
/// each Rust template: the ones the templates write in an `impl` of the policy,
/// the ones a template with no block of its own writes into the block it is
/// included into, and the ones of the runtime trait the policy implements.
fn rust_policy_methods(sources: &Sources, codes: &[Rc<str>]) -> Reserved {
    let mut methods = Reserved::default();
    for code in codes {
        let (bodies, outside) = rust_policy_blocks(code);
        for body in bodies {
            for pattern in member_patterns(Language::Rust) {
                methods.scrape(body, pattern);
            }
        }
        methods.scrape(&outside, &RUST_INDENTED_FN);
    }
    scan_runtime(sources, Language::Rust, &mut methods);
    methods
}

/// The fields the Rust policy struct declares beside the document's
/// variables, read off `codes`, the code of each Rust template.
fn rust_policy_fields(codes: &[Rc<str>]) -> Reserved {
    let mut fields = Reserved::default();
    for code in codes {
        for body in RUST_POLICY_STRUCT.captures_iter(code) {
            fields.scrape(&body[1], &RUST_POLICY_FIELD);
        }
    }
    fields
}
