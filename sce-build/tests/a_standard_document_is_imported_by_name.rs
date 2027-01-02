// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! SCE's standard algorithm library: a document imports a standard one by
//! its `sce:std/...` name, and that name resolves to the copy this
//! generator embeds — on every backend, with nothing copied beside the
//! importing document.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use sce_build::forge::blob_ref::{BLOB_LANES, BLOB_REF_DOCUMENT};
use sce_build::forge::codegen_matrix::{emitting, ALGORITHM_TEXT_BYTE_READ_BACKENDS};
use sce_build::forge::cost_term::{document_cost, AlgorithmCost, ImportCost, DEFAULT_CALL_BUDGET};
use sce_build::forge::diagnostic::DiagnosticCode;
use sce_build::forge::error::ValidationError;
use sce_build::forge::model::ForgeKind;
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::standard_host::HostLane;
use sce_build::generator::Language;
use sce_build::limits::Limits;
use sce_build::macrostep_cost::MacrostepCost;
use sce_build::{
    check_forge_files, compile_scxml_with_imports, DocumentLabel, ForgeCompileOptions,
    ForgeFileCheck,
};

const DAYS_FROM_CIVIL: &str = "sce:std/time/days_from_civil.scxml";

fn repo_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("sce-build has a parent")
        .to_path_buf()
}

fn walk(root: &Path, current: &Path, out: &mut BTreeMap<String, String>) {
    for entry in std::fs::read_dir(current).expect("read stdlib dir") {
        let path = entry.expect("dir entry").path();
        if path.is_dir() {
            walk(root, &path, out);
        } else if path.extension().is_some_and(|e| e == "scxml") {
            let rel = path.strip_prefix(root).expect("under root");
            out.insert(
                format!("sce:std/{}", rel.to_string_lossy().replace('\\', "/")),
                std::fs::read_to_string(&path).expect("read standard document"),
            );
        }
    }
}

/// The library a generator carries is the `stdlib/` tree it was built
/// from — every document, and nothing else. A floor, because an empty
/// library on both sides would agree.
#[test]
fn the_embedded_library_is_the_tree_on_disk() {
    let root = repo_root().join("stdlib");
    let mut on_disk = BTreeMap::new();
    walk(&root, &root, &mut on_disk);
    let embedded: BTreeMap<String, String> = sce_build::forge::stdlib::documents()
        .map(|(name, content)| (name, content.to_string()))
        .collect();
    assert!(
        on_disk.contains_key(DAYS_FROM_CIVIL),
        "the library holds days_from_civil"
    );
    assert_eq!(embedded, on_disk);
}

/// A standard document's name is the stem of its file, and no other standard
/// document has it, whichever directory of the library each is in. The unit a
/// document is written as is named for the document on every backend (a Swift
/// file of a target with no namespace of its own, a Kotlin or Go package), so
/// a consumer that generates two directories of the library into one place
/// writes two documents of one name as one file. Red if two standard
/// documents share a `name`, as a record of `sce:std/link` named `refusal`
/// did beside `sce:std/lift/refusal.scxml`, or if one is named apart from its
/// file, which two documents of one stem then hide.
#[test]
fn every_standard_document_has_a_name_no_other_has() {
    let mut named: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (path, content) in sce_build::forge::stdlib::documents() {
        let document = roxmltree::Document::parse(content).expect("a standard document parses");
        let name = document
            .root_element()
            .attribute("name")
            .unwrap_or_else(|| panic!("{path} states its name"))
            .to_string();
        let stem = Path::new(&path)
            .file_stem()
            .and_then(|stem| stem.to_str())
            .expect("a standard document has a stem")
            .to_string();
        assert_eq!(name, stem, "{path} is named as its file is");
        named.entry(name).or_default().push(path);
    }
    assert!(
        named.contains_key("link_refusal") && named.contains_key("refusal"),
        "the records of a link's refusal and of a lift's are in the library"
    );
    let shared: Vec<String> = named
        .iter()
        .filter(|(_, paths)| paths.len() > 1)
        .map(|(name, paths)| format!("{name}: {paths:?}"))
        .collect();
    assert!(
        shared.is_empty(),
        "standard documents of one name: {shared:?}"
    );
}

fn options_for(language: Language) -> ForgeCompileOptions {
    let mut options = ForgeCompileOptions::default();
    if matches!(language, Language::Go) {
        options.go_module_prefix = Some("example.com/consumer/generated".to_string());
    }
    options
}

/// A caller in `dir` that imports `src` and calls it. It declares
/// `may-fail` because `days_from_civil` does: a date that does not exist is
/// refused, and the caller hands that on.
fn caller(dir: &Path, src: &str) -> PathBuf {
    let path = dir.join("epoch_day_of.scxml");
    std::fs::write(
        &path,
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="epoch_day_of" version="1.0">
  <sce:import kind="algorithm" src="{src}" as="civil"/>
  <sce:signature>
    <sce:param name="year" type="int32"/>
    <sce:param name="month" type="uint8"/>
    <sce:param name="day" type="uint8"/>
    <sce:return type="int64" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="civil(year, month, day)"/>
  </sce:body>
</scxml>"#
        ),
    )
    .expect("write caller");
    path
}

/// A document imports `days_from_civil` by name, and the build set that
/// generates it lists the standard document by the same name: nothing is
/// staged beside the caller, on any backend.
#[test]
fn a_document_imports_a_standard_one_by_name_on_every_backend() {
    let dir = tempfile::tempdir().expect("tempdir");
    let caller = caller(dir.path(), DAYS_FROM_CIVIL);
    for language in emitting(ForgeKind::Statechart) {
        let outputs = compile_scxml_with_imports(
            &[],
            &[Path::new(DAYS_FROM_CIVIL), caller.as_path()],
            &sce_build::find_template_dir_for(language),
            language,
            &options_for(language),
            None,
        )
        .unwrap_or_else(|e| {
            panic!(
                "{}: the build set did not generate: {e}",
                language.canonical_name()
            )
        });
        let generated: String = outputs
            .iter()
            .flat_map(|(_, out)| out.files.iter().map(|(_, text)| text.as_str()))
            .collect();
        for name in ["days_from_civil", "epoch_day_of"] {
            assert!(
                generated
                    .to_ascii_lowercase()
                    .replace('_', "")
                    .contains(&name.replace('_', "")),
                "{}: nothing named {name} was generated",
                language.canonical_name()
            );
        }
    }
}

/// Whether a standard document is a statechart: its root names no Forge kind.
fn is_statechart(content: &str) -> bool {
    let document = roxmltree::Document::parse(content).expect("a standard document parses");
    document
        .root_element()
        .attribute(("http://sce.dev/ext", "kind"))
        .is_none()
}

/// Whether a standard document is a generic (docs/adr/0166, D1): its root
/// declares a parameter. A generic generates nothing written alone, only the
/// instance an import or the command line names, so it is no member of a set
/// written as it is; `every_standard_algorithm_generates_on_every_algorithm_backend`
/// generates each standard generic as an instance.
fn is_generic(content: &str) -> bool {
    let document = roxmltree::Document::parse(content).expect("a standard document parses");
    document.root_element().children().any(|child| {
        child.tag_name().namespace() == Some("http://sce.dev/ext")
            && matches!(
                child.tag_name().name(),
                "type-param" | "bound-param" | "algorithm-param"
            )
    })
}

/// The kind a standard document of a Forge kind names on its root.
fn kind_of(content: &str) -> ForgeKind {
    let document = roxmltree::Document::parse(content).expect("a standard document parses");
    let attr = document
        .root_element()
        .attribute(("http://sce.dev/ext", "kind"))
        .expect("a standard document of a Forge kind names its kind");
    ForgeKind::from_attr(attr).unwrap_or_else(|| panic!("a standard document of kind {attr}"))
}

/// Whether a standard document is a text codec: a codec whose encoding is a grammar
/// (docs/adr/0163, D16), which is served on the lanes that read a text by one.
fn is_text_codec(content: &str) -> bool {
    let document = roxmltree::Document::parse(content).expect("a standard document parses");
    document
        .root_element()
        .attribute(("http://sce.dev/ext", "encoding"))
        == Some("grammar")
}

/// A standard document of a Forge kind that is generated as it is written.
#[derive(Debug)]
struct Standard {
    name: String,
    kind: ForgeKind,
    text_codec: bool,
    /// Whether it reads a byte of a text at an index, itself or in an
    /// algorithm it imports ([`read_a_text_byte`]).
    text_byte_read: bool,
    /// Whether a value of it holds a reference to a blob ([`hold_a_blob`]).
    blob: bool,
}

/// Why a backend refuses a standard document.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Refusal {
    /// It does not generate the document's kind, or for a codec whose encoding
    /// is a grammar it does not read a text by one.
    Kind,
    /// It reads no byte of a text at an index (docs/adr/0166).
    TextByteRead,
    /// Its platform holds no blob, and so no reference to one (docs/adr/0153, D9).
    Blob,
}

/// Why `language` refuses `document`, or `None` where it generates it. The
/// lists of the generator say which lane serves what, so a lane that joins one
/// is held to the documents it left out the day it joins.
fn refusal(document: &Standard, language: Language) -> Option<Refusal> {
    let of_its_kind = emitting(document.kind).any(|lang| lang == language)
        && (!document.text_codec
            || sce_build::forge::print::TEXT_CODEC_LANES.contains(&HostLane::Generated(language)));
    if !of_its_kind {
        Some(Refusal::Kind)
    } else if document.text_byte_read && !ALGORITHM_TEXT_BYTE_READ_BACKENDS.contains(&language) {
        Some(Refusal::TextByteRead)
    } else if document.blob && !BLOB_LANES.contains(&HostLane::Generated(language)) {
        Some(Refusal::Blob)
    } else {
        None
    }
}

/// Whether `check` is the refusal of a byte of a text read at an index on
/// `language`, and of nothing else.
fn refuses_a_text_byte_alone(check: &ForgeFileCheck, language: Language) -> bool {
    let words = format!(
        "a byte of a text read at an index, on the {} lane",
        language.canonical_name()
    );
    !check.passed()
        && check.diagnostics.iter().all(|said| {
            said.code == DiagnosticCode::CodegenTextFacilityNotServed
                && said.message.contains(&words)
        })
}

/// The names of the documents of `library`, each a name and its text, a value of
/// which holds a reference to a blob: each that imports the standard record of one
/// (docs/adr/0153, D1), or a document that does. Read from the documents' own
/// imports and not asked of the generator, so a lane that refuses another document
/// as one of these is found.
fn hold_a_blob(library: &[(String, &str)]) -> BTreeSet<String> {
    let imports: Vec<(&str, Vec<String>)> = library
        .iter()
        .map(|(name, content)| {
            let document = roxmltree::Document::parse(content).expect("a standard document parses");
            let beside = name
                .rsplit_once('/')
                .expect("a standard name has a directory")
                .0;
            let read = document
                .root_element()
                .children()
                .filter(|child| child.has_tag_name(("http://sce.dev/ext", "import")))
                .filter_map(|import| import.attribute("src"))
                .map(|src| match src.starts_with("sce:std/") {
                    true => src.to_string(),
                    false => format!("{beside}/{src}"),
                })
                .collect();
            (name.as_str(), read)
        })
        .collect();
    let mut holders = BTreeSet::new();
    loop {
        let more: Vec<&str> = imports
            .iter()
            .filter(|(name, read)| {
                !holders.contains(*name)
                    && read
                        .iter()
                        .any(|src| src == BLOB_REF_DOCUMENT || holders.contains(src))
            })
            .map(|(name, _)| *name)
            .collect();
        if more.is_empty() {
            return holders;
        }
        holders.extend(more.into_iter().map(str::to_string));
    }
}

/// Whether `check` is the refusal of a reference to a blob, which a document
/// holds and its lane does not, and of nothing else.
fn refuses_a_blob_alone(check: &ForgeFileCheck) -> bool {
    let words = format!("reaches the standard record '{BLOB_REF_DOCUMENT}'");
    !check.passed()
        && check.diagnostics.iter().all(|said| {
            said.code == DiagnosticCode::CodegenStandardHostTypeNotServed
                && said.message.contains(&words)
        })
}

/// The names of `algorithms` that read a byte of a text at an index. Which
/// read is one is a question of an algorithm's typed expressions, so it is
/// asked of the generator, on the first lane that serves none: the lanes that
/// serve one are held to generating these, and each other lane to refusing
/// these and no other. None once every lane serves the read, when no lane
/// refuses a document for it.
fn read_a_text_byte(algorithms: &[PathBuf]) -> BTreeSet<PathBuf> {
    let Some(language) = emitting(ForgeKind::Algorithm)
        .find(|language| !ALGORITHM_TEXT_BYTE_READ_BACKENDS.contains(language))
    else {
        return BTreeSet::new();
    };
    check_forge_files(algorithms, language, &[], &options_for(language))
        .into_iter()
        .filter(|check| refuses_a_text_byte_alone(check, language))
        .map(|check| check.path)
        .collect()
}

/// Every standard document generates on every backend that generates its
/// kind, named as a consumer names it — the library is a promise to each of
/// them, so a document one of them cannot generate is not one it may hold —
/// and every other backend refuses it by its kind and its name, never by
/// generating something else: a seam's interface is generated by the lanes of
/// its kind alone (docs/adr/0170, D2), and a codec whose encoding is a grammar by
/// those that read a text by one (docs/adr/0163, D16). A lane that reads no byte
/// of a text at an index refuses an algorithm that reads one for that read and
/// for nothing else (docs/adr/0166), and a lane whose platform holds no blob
/// refuses a record that holds a reference to one for the reference and for
/// nothing else (docs/adr/0153, D9). Imports between standard documents
/// (`days_in_month` reads `is_leap_year` by a relative name) resolve inside
/// the library. A standard statechart is not imported but invoked or
/// generated by its name, and is held by
/// [`every_standard_statechart_generates_by_its_name_on_every_backend`]. A
/// standard generic generates only as an instance, and is left out
/// ([`is_generic`]).
#[test]
fn every_standard_document_generates_on_every_backend_of_its_kind() {
    let written: Vec<(String, &str)> = sce_build::forge::stdlib::documents()
        .filter(|(_, content)| !is_statechart(content) && !is_generic(content))
        .collect();
    let algorithms: Vec<PathBuf> = written
        .iter()
        .filter(|(_, content)| kind_of(content) == ForgeKind::Algorithm)
        .map(|(name, _)| PathBuf::from(name))
        .collect();
    let byte_readers = read_a_text_byte(&algorithms);
    let blobs = hold_a_blob(&written);
    let documents: Vec<Standard> = written
        .into_iter()
        .map(|(name, content)| Standard {
            kind: kind_of(content),
            text_codec: is_text_codec(content),
            text_byte_read: byte_readers.contains(Path::new(&name)),
            blob: blobs.contains(&name),
            name,
        })
        .collect();
    assert!(
        documents.len() >= 4,
        "the time documents are in the library: {documents:?}"
    );
    assert!(
        documents
            .iter()
            .any(|held| held.name == "sce:std/link/link_tx.scxml" && held.kind == ForgeKind::Seam),
        "the transmit seam of a link driver is in the library: {documents:?}"
    );
    assert!(
        documents
            .iter()
            .any(|held| held.name == "sce:std/scim/scim_path_text.scxml" && held.text_codec),
        "the grammar of a path is in the library: {documents:?}"
    );
    assert!(
        documents
            .iter()
            .any(|held| held.name == "sce:std/host/http_exchange_request.scxml" && held.blob),
        "a request whose body may be a blob is in the library: {documents:?}"
    );
    for language in emitting(ForgeKind::Statechart) {
        let generated: Vec<&Path> = documents
            .iter()
            .filter(|held| refusal(held, language).is_none())
            .map(|held| Path::new(held.name.as_str()))
            .collect();
        let outputs = compile_scxml_with_imports(
            &[],
            &generated,
            &sce_build::find_template_dir_for(language),
            language,
            &options_for(language),
            None,
        )
        .unwrap_or_else(|e| {
            panic!(
                "{}: the library did not generate: {e}",
                language.canonical_name()
            )
        });
        assert_eq!(
            outputs.len(),
            generated.len(),
            "{}: one output per standard document",
            language.canonical_name()
        );
        let refused_for = |why: Refusal| {
            documents
                .iter()
                .filter(move |held| refusal(held, language) == Some(why))
        };
        for Standard { name, kind, .. } in refused_for(Refusal::Kind) {
            let mut set = generated.clone();
            set.push(Path::new(name.as_str()));
            let refusal = compile_scxml_with_imports(
                &[],
                &set,
                &sce_build::find_template_dir_for(language),
                language,
                &options_for(language),
                None,
            )
            .err()
            .unwrap_or_else(|| {
                panic!(
                    "{}: {name} generated, and its kind {} does not on this backend",
                    language.canonical_name(),
                    kind.as_attr()
                )
            })
            .to_string();
            let stem = Path::new(name)
                .file_stem()
                .and_then(|s| s.to_str())
                .expect("a standard document has a stem");
            assert!(
                refusal.contains(kind.as_attr()) && refusal.contains(stem),
                "{}: {name} is not refused by its kind and its name: {refusal}",
                language.canonical_name()
            );
        }
        let readers: Vec<PathBuf> = refused_for(Refusal::TextByteRead)
            .map(|held| PathBuf::from(&held.name))
            .collect();
        for check in check_forge_files(&readers, language, &[], &options_for(language)) {
            assert!(
                refuses_a_text_byte_alone(&check, language),
                "{}: {} reads a byte of a text, which this lane does not serve, and its refusal \
                 is not that one alone: {:?}",
                language.canonical_name(),
                check.path.display(),
                check.diagnostics
            );
        }
        let holders: Vec<PathBuf> = refused_for(Refusal::Blob)
            .map(|held| PathBuf::from(&held.name))
            .collect();
        for check in check_forge_files(&holders, language, &[], &options_for(language)) {
            assert!(
                refuses_a_blob_alone(&check),
                "{}: {} holds a reference to a blob, which this lane does not serve, and its \
                 refusal is not that one alone: {:?}",
                language.canonical_name(),
                check.path.display(),
                check.diagnostics
            );
        }
    }
}

/// The facts of a directory (docs/adr/0238, "Decided while building step 8", item 6) are six
/// schemas, named for a directory and for no protocol: each is the event `directory.<name>`, each
/// states the moment it holds from as its valid time, and what a person or a group may not have,
/// its subject or its key, is absent where there is none and never an empty text.
#[test]
fn the_facts_of_a_directory_are_six_schemas_of_one_valid_time() {
    const SCE: &str = "http://sce.dev/ext";
    let facts: BTreeMap<String, Vec<(String, String)>> = sce_build::forge::stdlib::documents()
        .filter_map(|(name, content)| {
            let stem = name
                .strip_prefix("sce:std/directory/")?
                .strip_suffix(".scxml")?
                .to_string();
            let document = roxmltree::Document::parse(content).expect("a standard document parses");
            let root = document.root_element();
            assert_eq!(
                root.attribute((SCE, "event-name")),
                Some(format!("directory.{stem}").as_str()),
                "{name} is named by its file"
            );
            let fields: Vec<_> = root
                .descendants()
                .filter(|node| node.has_tag_name(("http://www.w3.org/2005/07/scxml", "data")))
                .collect();
            let valid: Vec<_> = fields
                .iter()
                .filter(|field| field.attribute((SCE, "valid-time")) == Some("from"))
                .filter_map(|field| field.attribute("id"))
                .collect();
            assert_eq!(valid, ["at"], "{name} holds from the moment `at`");
            let fields = fields
                .iter()
                .map(|field| {
                    let id = field.attribute("id").expect("a field has a name");
                    let ty = field.attribute((SCE, "type")).expect("a field has a type");
                    (id.to_string(), ty.to_string())
                })
                .collect();
            Some((stem, fields))
        })
        .collect();
    let id = "string[directory_id=128]";
    let subject = "optional<string[directory_subject=256]>";
    let key = "optional<string[directory_key=256]>";
    let issuer = "string[directory_issuer=1024]";
    let expected = [
        (
            "group_changed",
            vec![
                ("group", id),
                ("key", key),
                ("name", "string[directory_name=1024]"),
                ("at", "int64"),
            ],
        ),
        (
            "group_removed",
            vec![("group", id), ("key", key), ("at", "int64")],
        ),
        (
            "member_added",
            vec![("group", id), ("account", id), ("at", "int64")],
        ),
        (
            "member_removed",
            vec![("group", id), ("account", id), ("at", "int64")],
        ),
        (
            "person_changed",
            vec![
                ("account", id),
                ("issuer", issuer),
                ("subject", subject),
                ("active", "bool"),
                ("at", "int64"),
            ],
        ),
        (
            "person_removed",
            vec![
                ("account", id),
                ("issuer", issuer),
                ("subject", subject),
                ("at", "int64"),
            ],
        ),
    ];
    let expected: BTreeMap<String, Vec<(String, String)>> = expected
        .into_iter()
        .map(|(name, fields)| {
            let fields = fields
                .into_iter()
                .map(|(id, ty)| (id.to_string(), ty.to_string()))
                .collect();
            (name.to_string(), fields)
        })
        .collect();
    assert_eq!(facts, expected);
}

/// Whether a standard statechart reads a text by the grammar of a codec
/// (docs/adr/0163, D12), which not every lane does.
fn reads_a_text_by_a_grammar(content: &str) -> bool {
    let document = roxmltree::Document::parse(content).expect("a standard document parses");
    document.descendants().any(|node| {
        node.has_tag_name(("http://sce.dev/ext", "lift")) && node.has_attribute("codec")
    })
}

/// Whether a standard statechart is asked over HTTP (`transport: http_api`, docs/adr/0238, step
/// 8). What a request holds is past every stack, so such a machine is one of an application
/// processor, which keeps it on the heap, and its deployment places it on one.
fn is_asked_over_http(content: &str) -> bool {
    let document = roxmltree::Document::parse(content).expect("a standard document parses");
    document.descendants().any(|node| {
        node.has_tag_name(("http://www.w3.org/2005/07/scxml", "transition"))
            && node.attribute("event") == Some("service.request.http")
    })
}

/// A standard statechart, and what of it a backend is asked with.
#[derive(Debug, PartialEq)]
struct Statechart {
    name: String,
    by_a_grammar: bool,
    over_http: bool,
}

/// Every standard statechart generates by its library name, the name a parent
/// invokes it by (`sce:std/shared/record_list.scxml`) or a deployment names as
/// its machine (`sce:std/scim/provider.scxml`), with the standard documents it
/// imports read from the library and nothing on disk: on every backend, or, for
/// one that reads a text by a grammar, on those that do, and every other backend
/// refuses it, itself the lane the refusal names.
#[test]
fn every_standard_statechart_generates_by_its_name_on_every_backend() {
    let statecharts: Vec<Statechart> = sce_build::forge::stdlib::documents()
        .filter(|(_, content)| is_statechart(content))
        .map(|(name, content)| Statechart {
            name,
            by_a_grammar: reads_a_text_by_a_grammar(content),
            over_http: is_asked_over_http(content),
        })
        .collect();
    for (held, by_a_grammar, over_http) in [
        ("sce:std/shared/record_list.scxml", false, false),
        ("sce:std/scim/provider.scxml", true, true),
    ] {
        let held = Statechart {
            name: held.to_string(),
            by_a_grammar,
            over_http,
        };
        assert!(
            statecharts.contains(&held),
            "{held:?} is in the library: {statecharts:?}"
        );
    }
    for Statechart {
        name,
        by_a_grammar,
        over_http,
    } in &statecharts
    {
        for language in emitting(ForgeKind::Statechart) {
            let out = tempfile::tempdir().expect("tempdir");
            let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_sce-codegen"));
            command
                .args(["generate", name, "-l", language.canonical_name(), "-o"])
                .arg(out.path())
                .arg("--no-format")
                .current_dir(repo_root());
            if matches!(language, Language::Go) {
                command.args(["--go-module-prefix", "example.com/consumer/generated"]);
            }
            if *over_http {
                command.args(["--platform-class", "ap"]);
            }
            let run = command.output().expect("sce-codegen runs");
            let said = String::from_utf8_lossy(&run.stderr);
            if *by_a_grammar
                && !sce_build::forge::print::TEXT_CODEC_LANES
                    .contains(&HostLane::Generated(language))
            {
                assert_ne!(
                    run.status.code(),
                    Some(0),
                    "{name} generated for {}, which reads no text by a grammar",
                    language.canonical_name()
                );
                assert!(
                    said.contains(language.canonical_name()),
                    "{name}: the refusal does not name the lane {}:\n{said}",
                    language.canonical_name()
                );
                continue;
            }
            assert_eq!(
                run.status.code(),
                Some(0),
                "{name} did not generate for {}:\n{said}",
                language.canonical_name()
            );
            let written = std::fs::read_dir(out.path()).expect("output dir").count();
            assert!(
                written > 0,
                "{name} wrote nothing for {}",
                language.canonical_name()
            );
        }
    }
}

/// No standard document waives its cost (docs/adr/0169, D4): an exemption is
/// judged at the limits of one build, so one of a cost that reads a limit is
/// needed by a deployment and refused as stale by another, and neither can edit
/// the document. It declares a budget instead, a term of its limits. Red if a
/// standard document exempts its cost, in a signature or at its root.
#[test]
fn no_standard_document_exempts_its_cost() {
    const SCE: &str = "http://sce.dev/ext";
    let (mut exempting, mut budgeted) = (Vec::new(), 0);
    for (path, content) in sce_build::forge::stdlib::documents() {
        let document = roxmltree::Document::parse(content).expect("a standard document parses");
        for node in document.descendants() {
            if node.has_tag_name((SCE, "budget")) {
                budgeted += 1;
            }
            if node.has_tag_name((SCE, "exempt")) && node.attribute("obligation") == Some("cost") {
                exempting.push(path.clone());
            }
        }
    }
    // Both stand beside each other and are read alike, so a walk that finds the
    // budgets of the library would find an exemption.
    assert!(budgeted > 0, "the walk reads the budgets of the library");
    assert!(
        exempting.is_empty(),
        "a standard document declares <sce:budget ticks> as a term of its limits, and these \
         exempt their cost instead: {exempting:?}"
    );
}

/// What a call of the algorithm at `path` costs under `limits`, and the limits
/// its cost and its budget are read of.
fn cost_under(path: &Path, limits: &Limits) -> (AlgorithmCost, Vec<String>) {
    let _scope = sce_build::limits::scope(limits);
    let label = path.display().to_string();
    let text = std::fs::read_to_string(path).expect("read a standard document");
    let parsed = parse_forge_with_imports(
        &text,
        DocumentLabel {
            identifier: "standard",
            diagnostic_label: &label,
        },
    )
    .unwrap_or_else(|e| panic!("{label} at [{}] is read: {e:?}", limits.canonical()))
    .expect("a forge document");
    let beside = path.parent().expect("a standard document has a directory");
    let cost = match document_cost(&parsed.document, &parsed.imports, beside) {
        Some(ImportCost::Algorithm(cost)) => cost,
        other => panic!("{label} is an algorithm: {other:?}"),
    };
    (cost, sce_build::limits::declared())
}

/// A call of a standard algorithm is within its budget at every number a build
/// gives the limits it reads (docs/adr/0169, D4): each limit alone at 2^20, so a
/// budget that leaves one of them out is found, all of them at 2^16, and all at
/// one. A deployment that moves a limit cannot declare the budget of a document it
/// does not write. Red if a standard algorithm whose cost reads a limit declares
/// no budget, a number, or a term that leaves a limit out.
#[test]
fn every_standard_algorithm_is_within_its_budget_at_every_limit() {
    let root = repo_root().join("stdlib");
    let (mut past, mut judged) = (Vec::new(), 0);
    for (name, content) in sce_build::forge::stdlib::documents() {
        let document = roxmltree::Document::parse(content).expect("a standard document parses");
        let kind = document
            .root_element()
            .attribute(("http://sce.dev/ext", "kind"));
        if kind != Some("algorithm") {
            continue;
        }
        let path = root.join(name.trim_start_matches("sce:std/"));
        let (_, read) = cost_under(&path, &Limits::none());
        let every = |number: u32| {
            read.iter().fold(Limits::none(), |limits, limit| {
                limits.with(limit, number).expect("a limit")
            })
        };
        let mut moved: Vec<Limits> = read
            .iter()
            .map(|limit| Limits::none().with(limit, 1 << 20).expect("a limit"))
            .collect();
        if !read.is_empty() {
            moved.extend([every(1), every(1 << 16)]);
        }
        for limits in moved {
            let (cost, _) = cost_under(&path, &limits);
            // The cost of a generic is judged at each instance's arguments.
            let Some(value) = cost.term.at_build() else {
                continue;
            };
            judged += 1;
            let budget = cost.budget.unwrap_or(DEFAULT_CALL_BUDGET);
            if value > u128::from(budget) {
                past.push(format!(
                    "{name} at [{}]: {} is {value} ticks, past {budget}",
                    limits.canonical(),
                    cost.term
                ));
            }
        }
    }
    // Eighteen algorithms read a limit, each judged at three sets or more.
    assert!(judged >= 54, "the walk judged {judged} costs");
    assert!(past.is_empty(), "{}", past.join("\n"));
}

/// What a macrostep of a standard statechart costs at the limits of one build.
struct Judged {
    cost: MacrostepCost,
    /// The refusal of a build at those limits, where its cost is refused.
    refusal: Option<ValidationError>,
    /// The limits the document's bounds are read of.
    limits: Vec<String>,
}

/// What a macrostep of the statechart at `path` costs under `limits`; or why the
/// document is not read there, which is a refusal of its own: a text it holds is
/// longer than the limit.
fn macrostep_under(path: &Path, limits: &Limits) -> Result<Judged, String> {
    let _scope = sce_build::limits::scope(limits);
    let model = sce_build::parser::SCXMLParser::new()
        .parse_file(path.to_str().expect("a utf-8 path"))
        .map_err(|e| format!("{e:?}"))?;
    let beside = path.parent().expect("a standard document has a directory");
    let cost = MacrostepCost::of(&model, beside);
    let refusal = cost.refusal(&model);
    Ok(Judged {
        cost,
        refusal,
        limits: sce_build::limits::declared(),
    })
}

/// A macrostep of a standard statechart is refused for its cost at no numbers a
/// build gives the limits it reads (docs/adr/0169, D4), as a call of a standard
/// algorithm is not: as it is written, all of them at one number, and each moved
/// alone, from what is written and from builds so small that the internal queue of
/// the shared list counts. A cost past 2^64 - 1 is left out: it is past every
/// budget a document can declare, and is refused. Red if a standard statechart
/// whose cost reads a limit declares no budget, a number, or a term that leaves a
/// limit out.
#[test]
fn every_standard_statechart_is_within_its_budget_at_every_limit() {
    let root = repo_root().join("stdlib");
    let (mut past, mut judged) = (Vec::new(), 0);
    for (name, content) in sce_build::forge::stdlib::documents() {
        if !is_statechart(content) {
            continue;
        }
        let path = root.join(name.trim_start_matches("sce:std/"));
        let written = macrostep_under(&path, &Limits::none())
            .unwrap_or_else(|why| panic!("{name} is not read as it is written: {why}"));
        // The limits of a grammar and of a regular expression say how large a
        // one the generator reads, and no bound of the document.
        let bounds: Vec<&String> = written
            .limits
            .iter()
            .filter(|limit| !limit.starts_with("regexp_") && !limit.starts_with("grammar_"))
            .collect();
        // Each limit at `rest`, or as it is written, and `moved` at its own number:
        // a build gives a limit one number.
        let build = |rest: Option<u32>, moved: Option<(&str, u32)>| {
            bounds.iter().fold(Limits::none(), |limits, limit| {
                let number = match moved {
                    Some((name, number)) if name == limit.as_str() => Some(number),
                    _ => rest,
                };
                match number {
                    Some(number) => limits.with(limit, number).expect("a limit"),
                    None => limits,
                }
            })
        };
        let mut builds = vec![Limits::none()];
        for number in [1, 2, 3, 4, 8, 16, 64, 256, 1024, 4096, 1 << 16] {
            builds.push(build(Some(number), None));
        }
        for limit in &bounds {
            for number in [1, 1 << 20] {
                builds.push(build(None, Some((limit.as_str(), number))));
            }
            for small in [1, 2] {
                for number in [4, 8, 16, 64, 1 << 20] {
                    builds.push(build(Some(small), Some((limit.as_str(), number))));
                }
            }
        }
        for limits in builds {
            let Ok(at) = macrostep_under(&path, &limits) else {
                continue;
            };
            let value = at.cost.term().and_then(|term| term.at_build());
            if value.is_some_and(|ticks| ticks > u128::from(u64::MAX)) {
                continue;
            }
            judged += usize::from(value.is_some());
            if let Some(refusal) = at.refusal {
                past.push(format!("{name} at [{}]: {refusal}", limits.canonical()));
            }
        }
    }
    // The shared list alone has a cost at more than fifty of the builds above.
    assert!(judged >= 50, "the walk judged {judged} costs");
    assert!(past.is_empty(), "{}", past.join("\n"));
}

/// The endpoint for provisioning and each algorithm of it whose work grows with
/// what one resource holds generate at bounds a deployment moves, below the ones
/// the documents state and past them: nobody but the library can declare the
/// budget of a standard document, so what it declares holds at every number a
/// build gives its limits. Red if an algorithm waives its cost, which is refused
/// where the bounds are small enough to be within the default budget, or if it
/// declares none and the bounds take it past the default; or if the record of a
/// revocation holds an issuer or a subject to a number of its own, which the
/// provider's then passes.
#[test]
fn the_scim_endpoint_generates_at_the_bounds_a_deployment_moves() {
    const ALGORITHMS: [&str; 2] = [
        "sce:std/scim/scim_distinct.scxml",
        "sce:std/scim/scim_same_rows.scxml",
    ];
    // 4096 values of 4096 bytes are 2^24 bytes to compare, past the default
    // budget of a call with anything beside them.
    let mut asked: Vec<(&str, &str, &[&str])> = Vec::new();
    for algorithm in ALGORITHMS {
        for moved in ["scim_values=4", "scim_values=32", "scim_values=4096"] {
            asked.push((algorithm, moved, &[]));
        }
    }
    // A person is told of, and revoked, at the bounds the directory keeps them
    // at, so those two move together in every record that names the person.
    for moved in [
        "scim_values=32",
        "directory_issuer=2048",
        "directory_subject=512",
    ] {
        asked.push((
            "sce:std/scim/provider.scxml",
            moved,
            &["--with-imports", "--platform-class", "ap"],
        ));
    }
    for (document, moved, with) in asked {
        let out = tempfile::tempdir().expect("tempdir");
        let run = std::process::Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
            .args(["generate", document, "-l", "rust", "--no-format"])
            .args(["--limit", moved])
            .args(with)
            .arg("-o")
            .arg(out.path())
            .current_dir(repo_root())
            .output()
            .expect("sce-codegen runs");
        assert_eq!(
            run.status.code(),
            Some(0),
            "{document} at {moved}:\n{}",
            String::from_utf8_lossy(&run.stderr)
        );
    }
}

/// `sce-codegen generate` takes a standard document by the name a consumer
/// imports it by, and writes a depfile a build system can keep fresh: the
/// standard name is in the generator, so it is not listed as a file — a
/// file that never exists reads as always out of date.
#[test]
fn the_cli_generates_a_standard_document_by_its_name() {
    let out = tempfile::tempdir().expect("tempdir");
    let depfile = out.path().join("days_in_month.d");
    let run = std::process::Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .args([
            "generate",
            "sce:std/time/days_in_month.scxml",
            "-l",
            "rust",
            "-o",
        ])
        .arg(out.path())
        .arg("--write-deps")
        .arg(&depfile)
        .current_dir(repo_root())
        .output()
        .expect("sce-codegen runs");
    assert_eq!(
        run.status.code(),
        Some(0),
        "generation failed:\n{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let written: Vec<String> = std::fs::read_dir(out.path())
        .expect("output dir")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        written.iter().any(|name| name.ends_with(".rs")),
        "no Rust source was written: {written:?}"
    );
    let deps = std::fs::read_to_string(&depfile).expect("depfile written");
    assert!(
        !deps.contains("sce:std"),
        "the depfile names a standard document:\n{deps}"
    );

    let missing = std::process::Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .args([
            "generate",
            "sce:std/time/no_such_day.scxml",
            "-l",
            "rust",
            "-o",
        ])
        .arg(out.path())
        .current_dir(repo_root())
        .output()
        .expect("sce-codegen runs");
    assert_ne!(
        missing.status.code(),
        Some(0),
        "an unknown standard document generated"
    );
    assert!(
        String::from_utf8_lossy(&missing.stderr).contains("standard library"),
        "the refusal names the library: {}",
        String::from_utf8_lossy(&missing.stderr)
    );
}

/// A standard name the library does not hold is refused as a missing
/// import, and the refusal says where it looked — so an author reading it
/// does not go looking for a file on disk.
#[test]
fn a_standard_name_the_library_lacks_is_refused_where_it_looked() {
    let dir = tempfile::tempdir().expect("tempdir");
    let caller = caller(dir.path(), "sce:std/time/days_from_civl.scxml");
    let result = compile_scxml_with_imports(
        &[],
        &[caller.as_path()],
        &sce_build::find_template_dir_for(Language::Rust),
        Language::Rust,
        &options_for(Language::Rust),
        None,
    );
    let text = match result {
        Ok(_) => panic!("an unknown standard document was accepted"),
        Err(err) => err.to_string(),
    };
    assert!(
        text.contains("days_from_civl") && text.contains("standard library"),
        "the refusal names the document and the library: {text}"
    );
}

/// A parent that invokes `child` (an `<invoke src>`) and hands it `announce`.
fn invoking_parent(dir: &Path, child: &str) -> PathBuf {
    let path = dir.join("holder.scxml");
    std::fs::write(
        &path,
        format!(
            r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" initial="s" datamodel="sce-static" name="holder">
  <state id="s">
    <invoke type="scxml" id="list" src="{child}">
      <param name="announce" expr="true"/>
    </invoke>
  </state>
</scxml>"#
        ),
    )
    .expect("write parent");
    path
}

/// A parent invokes a standard statechart by its library name, and the child is
/// the library's: nothing is staged beside the parent, and the child is generated
/// beside it under the name an in-line child is given, with the document written
/// out for the build steps that read a child's text.
#[test]
fn a_parent_invokes_a_standard_statechart_by_its_name() {
    let dir = tempfile::tempdir().expect("tempdir");
    let parent = invoking_parent(dir.path(), "sce:std/shared/record_list.scxml");
    let out = tempfile::tempdir().expect("tempdir");
    let run = std::process::Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .args(["generate"])
        .arg(&parent)
        .args(["-l", "rust", "-o"])
        .arg(out.path())
        .current_dir(repo_root())
        .output()
        .expect("sce-codegen runs");
    assert_eq!(
        run.status.code(),
        Some(0),
        "the parent did not generate:\n{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let written: Vec<String> = std::fs::read_dir(out.path())
        .expect("output dir")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    for name in [
        "holder_sm.rs",
        "holder__sce_synth_invoke__list_sm.rs",
        "holder__sce_synth_invoke__list.scxml",
    ] {
        assert!(
            written.iter().any(|w| w == name),
            "{name} was not written: {written:?}"
        );
    }
    let child = std::fs::read_to_string(out.path().join("holder__sce_synth_invoke__list_sm.rs"))
        .expect("the child");
    assert!(
        child.contains("record_list.register"),
        "the child is the standard list, which tells its parent what a register holds"
    );
}

/// A child named by a standard name the library does not hold is refused at the
/// `<invoke>`, naming the library as where it looked.
#[test]
fn a_standard_child_the_library_lacks_is_refused_where_it_looked() {
    let dir = tempfile::tempdir().expect("tempdir");
    let parent = invoking_parent(dir.path(), "sce:std/shared/record_lsit.scxml");
    let out = tempfile::tempdir().expect("tempdir");
    let run = std::process::Command::new(env!("CARGO_BIN_EXE_sce-codegen"))
        .args(["generate"])
        .arg(&parent)
        .args(["-l", "rust", "-o"])
        .arg(out.path())
        .current_dir(repo_root())
        .output()
        .expect("sce-codegen runs");
    assert_ne!(
        run.status.code(),
        Some(0),
        "an unknown standard child generated"
    );
    let stderr = String::from_utf8_lossy(&run.stderr);
    assert!(
        stderr.contains("record_lsit") && stderr.contains("standard library"),
        "the refusal names the document and the library: {stderr}"
    );
}
