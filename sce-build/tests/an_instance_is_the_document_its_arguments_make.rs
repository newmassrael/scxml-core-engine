// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! An instance is the document its arguments make (docs/adr/0166, D5, step 4
//! of its order of work): an import of a generic given every argument is read
//! as the generic with each parameter written as its argument, and judged as a
//! written document is.
//!
//! C5 is judged on the fixtures of `sce-build/tests/fixtures/instance/`: the
//! generic union at `uint64` and 1024, and the generic entry at `uint64`, are
//! node for node the standard documents they were generalised from. A refusal
//! of an instance is judged where it stands, on the generic's line, reached
//! from the import and from each argument it passes; an identity is judged as
//! D3 defines it; the arguments that name each other in a cycle are refused
//! where the importer's imports are read; and a type argument that holds a
//! map walked in the order of a comparison names the comparison by its
//! document (docs/adr/0207, D1).

use crate::common;

use std::path::{Path, PathBuf};

use common::generic_documents::tree_without_arguments;
use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, ImportError, Located, RelatedRole};
use sce_build::forge::import_source::{imported, label_of, ImportFailure, Imported};
use sce_build::forge::instance::{identify, GenericDocument, InstanceIdentity, InstanceImport};
use sce_build::forge::model::{ForgeDocument, ForgeImport, ForgeKind, ParsedForge};
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::DocumentLabel;

const LABEL: DocumentLabel<'static> = DocumentLabel {
    identifier: "probe",
    diagnostic_label: "probe.scxml",
};

fn manifest_dir() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

/// The fixtures of this test: the two generics and their importer.
fn fixtures() -> PathBuf {
    manifest_dir().join("tests/fixtures/instance")
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// `text`, an importer, parsed as the library parses a document.
fn parse(text: &str) -> ParsedForge {
    parse_forge_with_imports(text, LABEL)
        .unwrap_or_else(|e| panic!("the importer parses: {e:?}"))
        .expect("a forge document")
}

/// The import of `importer` whose alias is `alias`.
fn import_named<'p>(importer: &'p ParsedForge, alias: &str) -> &'p ForgeImport {
    importer
        .imports
        .iter()
        .find(|import| import.alias == alias)
        .unwrap_or_else(|| panic!("an import as `{alias}`"))
}

/// The document `import` names, read from `dir` as every reader of an
/// imported document reads it.
fn read_import(dir: &Path, import: &ForgeImport) -> Result<Imported, Located<ForgeError>> {
    match imported(dir, import) {
        Ok(imported) => Ok(imported),
        Err(ImportFailure::Refused(refusal)) => Err(refusal),
        Err(ImportFailure::Unread(error)) => panic!("the document reads: {error}"),
    }
}

/// docs/adr/0166, C5: the generic union of the fixtures at `uint64` and
/// 1024 is, node for node, `sce:std/merge/orset_union.scxml`, and the generic
/// entry at `uint64` is `sce:std/merge/orset_entry.scxml`. Each instance
/// parses under its generic's file and is named for its unit (D6), so the
/// standard document is parsed under the same file and the same name: the
/// trees, the imports' lines and the parameters (none) are the standard
/// documents'. The one thing an instance writes otherwise is
/// what D5 makes of an import at the generic's own parameter: the union's
/// import of the entry passes it `uint64`, where the standard union imports
/// the standard entry, which is that instance.
#[test]
fn an_instance_of_the_generic_union_is_the_standard_union_node_for_node() {
    let dir = fixtures();
    let importer = parse(&read(&dir.join("tag_union.scxml")));
    let standard = manifest_dir()
        .parent()
        .expect("sce-build has a parent")
        .join("stdlib/merge");
    for (alias, document) in [
        ("orset_union", "orset_union.scxml"),
        ("Tag", "orset_entry.scxml"),
    ] {
        let got = read_import(&dir, import_named(&importer, alias))
            .unwrap_or_else(|refused| panic!("{alias}: the instance is read: {refused:?}"));
        assert!(
            got.source.instance.is_some(),
            "{alias}: the import is read as an instance"
        );
        let instance = got.parsed.expect("an instance is a forge document");
        assert!(
            instance.parameters.is_empty(),
            "{alias}: an instance declares no parameter"
        );
        let written = std::fs::read_to_string(standard.join(document))
            .unwrap_or_else(|e| panic!("read the standard {document}: {e}"));
        let unit = instance.document.name().to_string();
        let standard_name = document.trim_end_matches(".scxml");
        assert!(
            unit.starts_with(&format!("{standard_name}_")),
            "{alias}: the instance is named for its generic and its arguments, got {unit}"
        );
        let written = written.replacen(
            &format!(" name=\"{standard_name}\""),
            &format!(" name=\"{unit}\""),
            1,
        );
        let label = DocumentLabel {
            identifier: &unit,
            diagnostic_label: label_of(&got.source.path).diagnostic_label,
        };
        let written = parse_forge_with_imports(&written, label)
            .unwrap_or_else(|e| panic!("the standard {document} parses: {e:?}"))
            .expect("a forge document");
        assert_eq!(
            tree_without_arguments(&instance),
            tree_without_arguments(&written),
            "{alias}: the instance is the standard document node for node"
        );
        let lines = |parsed: &ParsedForge| {
            parsed
                .imports
                .iter()
                .map(|import| (import.alias.clone(), import.line))
                .collect::<Vec<_>>()
        };
        assert_eq!(lines(&instance), lines(&written), "{alias}");
        assert!(written
            .imports
            .iter()
            .all(|import| import.arguments.is_empty()));
    }
    let union = read_import(&dir, import_named(&importer, "orset_union"))
        .expect("the instance is read")
        .parsed
        .expect("a forge document");
    let entry = import_named(&union, "Entry");
    assert_eq!(entry.arguments.types.len(), 1);
    assert_eq!(entry.arguments.types[0].name, "E");
    assert_eq!(entry.arguments.types[0].ty.to_string(), "uint64");
    assert!(entry.arguments.bounds.is_empty());
    assert!(entry.arguments.algorithms.is_empty());
    let ForgeDocument::Algorithm(algorithm) = &union.document else {
        panic!("an algorithm, got {:?}", union.document.kind());
    };
    let returned = algorithm
        .signature
        .return_type
        .as_ref()
        .expect("the union returns");
    assert_eq!(returned.to_string(), "list<record:Entry>[1024]");
}

/// The identity of the instance of the generic union that `importer`, a
/// document of `tag_union.scxml`'s shape, names by its import `orset_union`.
fn identity_of(importer: &str) -> InstanceIdentity {
    let dir = fixtures();
    let path = dir.join("orset_union.scxml");
    let text = read(&path);
    let generic = parse_forge_with_imports(&text, label_of(&path))
        .unwrap_or_else(|e| panic!("the generic parses: {e:?}"))
        .expect("a forge document");
    let importer = parse(importer);
    let import = import_named(&importer, "orset_union");
    identify(
        GenericDocument {
            path: &path,
            text: &text,
            parsed: &generic,
        },
        InstanceImport {
            src: &import.src,
            arguments: &import.arguments,
            base_dir: &dir,
        },
    )
    .unwrap_or_else(|refused| panic!("the instance is identified: {refused:?}"))
}

/// docs/adr/0166, D3 and D6: an instance is its generic and its canonical
/// arguments, a named limit by its number in this build, so a bound written
/// as a number and one written as the limit it resolves to name one instance,
/// one unit; another number names another.
#[test]
fn an_instance_is_its_generic_and_its_canonical_arguments() {
    let written = read(&fixtures().join("tag_union.scxml"));
    assert!(written.contains(r#"bound="1024""#));
    let by_number = identity_of(&written);
    let by_limit =
        identity_of(&written.replace(r#"bound="1024""#, r#"bound="merge_entries=1024""#));
    let other = identity_of(&written.replace(r#"bound="1024""#, r#"bound="512""#));
    assert_eq!(by_number, by_limit);
    assert_eq!(by_number.text(), by_limit.text());
    assert_ne!(by_number, other);
    assert_ne!(by_number.text(), other.text());
    assert_eq!(
        by_number.unit_name("orset_union"),
        "orset_union_T1_En6_uint64B13_merge_entries1024"
    );
    assert_eq!(
        other.unit_name("orset_union"),
        "orset_union_T1_En6_uint64B13_merge_entries512"
    );
}

/// An algorithm named `name` that compares two `uint16` keys, the smaller
/// first.
fn comparison(name: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="algorithm" name="{name}">
  <sce:signature>
    <sce:param name="x" type="uint16"/>
    <sce:param name="y" type="uint16"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="x &lt; y"/>
  </sce:body>
</scxml>
"#
    )
}

/// A generic algorithm `held` that takes a value of its type parameter `T`.
const HELD: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="algorithm" name="held">
  <sce:type-param name="T"/>
  <sce:signature>
    <sce:param name="a" type="$T"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="true"/>
  </sce:body>
</scxml>
"#;

/// An algorithm that imports `src` as a document of `kind` under `alias`,
/// and `held.scxml` at a set of `uint16` walked in the order `alias`.
fn holder_of_ordered(kind: &str, src: &str, alias: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="algorithm" name="holder">
  <sce:import kind="{kind}" src="{src}" as="{alias}"/>
  <sce:import kind="algorithm" src="held.scxml" as="held">
    <sce:type-arg name="T" type="set&lt;uint16, order:{alias}&gt;[4]"/>
  </sce:import>
  <sce:signature>
    <sce:param name="x" type="uint16"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="true"/>
  </sce:body>
</scxml>
"#
    )
}

/// The identity of the instance of `held.scxml`, written in `dir`, that
/// `importer` names by its import `held`, or its refusal.
fn held_identity(dir: &Path, importer: &str) -> Result<InstanceIdentity, Located<ForgeError>> {
    let path = dir.join("held.scxml");
    let generic = parse_forge_with_imports(HELD, label_of(&path))
        .unwrap_or_else(|e| panic!("the generic parses: {e:?}"))
        .expect("a forge document");
    let importer = parse(importer);
    let import = import_named(&importer, "held");
    identify(
        GenericDocument {
            path: &path,
            text: HELD,
            parsed: &generic,
        },
        InstanceImport {
            src: &import.src,
            arguments: &import.arguments,
            base_dir: dir,
        },
    )
}

/// docs/adr/0207, D1 and D6, with docs/adr/0166, D3 and D5: a type argument
/// that holds a map or a set walked in the order of a comparison names the
/// comparison by the importer's alias of it, as it names a record. The
/// instance imports that document as an algorithm under an alias of its own
/// and writes the order by it, and its identity holds the comparison by its
/// document: two aliases of one comparison name one instance, and another
/// comparison names another. An order that names an import of another kind
/// names no comparison, and the argument is refused where the instance is
/// identified.
#[test]
fn a_type_argument_names_the_order_of_its_map_by_the_comparisons_document() {
    let dir = tempfile::tempdir().expect("tempdir");
    let dir = dir.path();
    for name in ["before", "after"] {
        std::fs::write(dir.join(format!("{name}.scxml")), comparison(name))
            .expect("write a comparison");
    }
    std::fs::write(dir.join("held.scxml"), HELD).expect("write the generic");
    let importer = parse(&holder_of_ordered("algorithm", "before.scxml", "Before"));
    let got = read_import(dir, import_named(&importer, "held"))
        .unwrap_or_else(|refused| panic!("the instance is read: {refused:?}"));
    let made = got
        .source
        .instance
        .as_ref()
        .expect("the import is read as an instance");
    let instance = got
        .parsed
        .as_ref()
        .expect("an instance is a forge document");
    let ordered_by = instance
        .imports
        .iter()
        .find(|import| import.src.ends_with("before.scxml"))
        .expect("the instance imports the comparison");
    assert_eq!(ordered_by.kind, ForgeKind::Algorithm);
    assert!(
        made.added.contains(&ordered_by.alias),
        "the instance adds the import: {:?}",
        made.added
    );
    let ForgeDocument::Algorithm(algorithm) = &instance.document else {
        panic!("an algorithm, got {:?}", instance.document.kind());
    };
    assert_eq!(
        algorithm.signature.params[0].sce_type.to_string(),
        format!("set<uint16, order:{}>", ordered_by.alias)
    );
    let identity = |kind: &str, src: &str, alias: &str| {
        held_identity(dir, &holder_of_ordered(kind, src, alias))
    };
    let named = |src: &str, alias: &str| {
        identity("algorithm", src, alias)
            .unwrap_or_else(|refused| panic!("the instance is identified: {refused:?}"))
    };
    assert_eq!(
        named("before.scxml", "Before"),
        named("before.scxml", "Earlier")
    );
    assert_ne!(
        named("before.scxml", "Before"),
        named("after.scxml", "Before")
    );
    let refused = identity("enum", "before.scxml", "Before")
        .expect_err("an order that names no algorithm is refused");
    let diagnostic = &refused.error.to_diagnostics()[0];
    assert_eq!(
        diagnostic.code,
        DiagnosticCode::TypeParamArgumentOutsideClass,
        "{}",
        diagnostic.code.as_str()
    );
    let said = refused.error.to_string();
    assert!(
        said.contains("names `Before` as the order of a map or a set")
            && said.contains("not an algorithm"),
        "{said}"
    );
}

/// docs/adr/0166, D5: an argument that leaves the instance a number its
/// grammar refuses is refused by that number's own code, on the generic's
/// line, in the generic's file, with a `reached-from` site at the import
/// that made the instance and at the argument it passes
/// (SCE_ERROR_CONTRACT §2.4). `counted.scxml` holds at least two elements,
/// and the import gives it one as the most.
#[test]
fn a_refusal_by_a_number_names_the_generics_line_and_the_import() {
    let dir = fixtures();
    let importer = parse(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="holder" sce:event-name="probe.holder">
  <sce:import kind="event-schema" src="counted.scxml" as="Counted">
    <sce:bound-arg name="N" bound="1"/>
  </sce:import>
  <datamodel>
    <data id="inner" sce:type="record:Counted" sce:direction="in"/>
  </datamodel>
</scxml>
"#,
    );
    let refused = read_import(&dir, import_named(&importer, "Counted"))
        .expect_err("the instance's list has no value");
    let diagnostic = &refused.error.to_diagnostics()[0];
    assert_eq!(
        diagnostic.code,
        DiagnosticCode::ValidationLowerCountPastBound,
        "{}",
        diagnostic.code.as_str()
    );
    let generic = dir.join("counted.scxml");
    assert_eq!(refused.location.file, label_of(&generic).diagnostic_label);
    assert_eq!(refused.location.line, Some(12), "the generic's field");
    let reached: Vec<(&str, Option<u32>, Option<&str>)> = refused
        .related()
        .iter()
        .filter(|site| site.role == RelatedRole::ReachedFrom)
        .map(|site| {
            (
                site.location.file.as_str(),
                site.location.line,
                site.actual.as_deref(),
            )
        })
        .collect();
    assert_eq!(
        reached,
        [
            ("probe.scxml", Some(3), Some("counted.scxml")),
            ("probe.scxml", Some(4), Some("N = 1")),
        ]
    );
}

/// The refusal of `text`, an importer, where its imports are read.
fn refused(text: &str) -> Located<ForgeError> {
    parse_forge_with_imports(text, LABEL).expect_err("the importer is refused")
}

/// The cycle a refusal names, its code and its line.
fn cycle_of(refused: &Located<ForgeError>) -> (Vec<String>, DiagnosticCode, Option<u32>) {
    let ForgeError::Import(ImportError::ArgumentCycle { cycle }) = &refused.error else {
        panic!("an argument cycle, got {:?}", refused.error);
    };
    let diagnostic = &refused.error.to_diagnostics()[0];
    assert_eq!(
        diagnostic.actual.as_deref(),
        cycle.first().map(String::as_str)
    );
    (cycle.clone(), diagnostic.code, refused.location.line)
}

/// docs/adr/0166, D3: two imports whose type arguments name each other
/// would make a type that holds itself and an identity with no end; one
/// whose type argument names itself, likewise. Each is refused where the
/// importer's imports are read, at the import of the cycle written first,
/// naming the aliases on it.
#[test]
fn type_arguments_that_name_each_other_are_refused_as_a_cycle() {
    let holder = |a: &str, b: &str| {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="event-schema" name="holder" sce:event-name="probe.holder">
  <sce:import kind="event-schema" src="generic_entry.scxml" as="A">
    <sce:type-arg name="E" type="{a}"/>
    <sce:bound-arg name="N" bound="8"/>
  </sce:import>
  <sce:import kind="event-schema" src="generic_entry.scxml" as="B">
    <sce:type-arg name="E" type="{b}"/>
    <sce:bound-arg name="N" bound="8"/>
  </sce:import>
  <datamodel>
    <data id="inner" sce:type="record:A" sce:direction="in"/>
  </datamodel>
</scxml>
"#
        )
    };
    assert_eq!(
        cycle_of(&refused(&holder("record:B", "record:A"))),
        (
            vec!["A".to_string(), "B".to_string(), "A".to_string()],
            DiagnosticCode::TypeParamArgumentCycle,
            Some(3)
        )
    );
    assert_eq!(
        cycle_of(&refused(&holder("uint64", "list&lt;record:B&gt;[4]"))),
        (
            vec!["B".to_string(), "B".to_string()],
            DiagnosticCode::TypeParamArgumentCycle,
            Some(7)
        )
    );
    // An argument that names another import with no way back is no cycle.
    parse(&holder("record:B", "uint64"));
}

/// docs/adr/0166, D3: two imports of a generic algorithm, each passed the
/// other as its algorithm argument, would make instances that call each other
/// with no first. Refused where the importer's imports are read, as a type
/// cycle is.
#[test]
fn algorithm_arguments_that_name_each_other_are_refused_as_a_cycle() {
    let ordered = |f: &str, g: &str| {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0" sce:kind="algorithm" name="ordered">
  <sce:import kind="algorithm" src="less_than.scxml" as="less_than"/>
  <sce:import kind="algorithm" src="first_of.scxml" as="f">
    <sce:type-arg name="T" type="uint32"/>
    <sce:algorithm-arg name="before" ref="{f}"/>
  </sce:import>
  <sce:import kind="algorithm" src="first_of.scxml" as="g">
    <sce:type-arg name="T" type="uint32"/>
    <sce:algorithm-arg name="before" ref="{g}"/>
  </sce:import>
  <sce:signature>
    <sce:param name="a" type="uint32"/>
    <sce:param name="b" type="uint32"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="f(a, b)"/>
  </sce:body>
</scxml>
"#
        )
    };
    assert_eq!(
        cycle_of(&refused(&ordered("g", "f"))),
        (
            vec!["f".to_string(), "g".to_string(), "f".to_string()],
            DiagnosticCode::TypeParamArgumentCycle,
            Some(4)
        )
    );
    // Each passed the written order, or one the other, is no cycle.
    parse(&ordered("less_than", "less_than"));
    parse(&ordered("less_than", "f"));
}
