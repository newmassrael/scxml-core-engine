// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! An algorithm reads an element of a list of records at an index by a field,
//! `xs[i].f` (SCE_FORGE.md §4.12), on every backend that generates algorithms:
//! a list parameter's, a working list's and the output's, each as the backend
//! reads any element of that list, and the field as it reads that field of a
//! record the body names: a number, a `bool`, a value of an enum, a value that
//! may be absent and a text alike. The read is an index read of the integer
//! arithmetic contract (§3.4.1), one rule for every list: checked where it runs
//! in a `may-fail` body unless the analysis proves it inside, and refused in a
//! body that declares no failure unless it proves it.
//!
//! * A `may-fail` body reads a parameter's element at an index no guard holds
//!   inside through each backend's checked read, and a working list's and the
//!   output's under a length guard through its plain read.
//! * A body that declares no failure reads under a length guard, Rust through
//!   the proved read, and is refused at a read no guard holds inside.
//! * A text is compared, counted, lent to a `string` parameter and copied
//!   into a record's text field, in each backend's read-only text; a value of
//!   an enum is compared with its enum's values; a value that may be absent is
//!   tested and read with a default, and its `.value` is refused, since an
//!   element read at an index is no subject a test proves present.
//! * A field the element's schema does not declare is refused at the field.
//! * The element whole is copied into a record local of its own record, in a
//!   `may-fail` body, as each backend copies a record; a copy in a body that
//!   declares no failure, or into a local of another record, is refused.

use std::path::{Path, PathBuf};

use sce_build::forge::codegen_matrix::{emitting, emitting_in_part};
use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located};
use sce_build::forge::model::ForgeKind;
use sce_build::generator::{GeneratedOutput, Language};
use sce_build::{compile_forge_file, ForgeCompileOptions};

/// A record of a `uint64` and a `uint32`.
const PAIR: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe_pair" sce:event-name="probe.pair">
  <datamodel>
    <data id="hi" sce:type="uint64" sce:direction="in"/>
    <data id="lo" sce:type="uint32" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// A record of a `uint64` and a text.
const NAMED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe_named" sce:event-name="probe.named">
  <datamodel>
    <data id="hi" sce:type="uint64" sce:direction="in"/>
    <data id="name" sce:type="string" sce:max-size="8" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// The values of an enum.
const KIND: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="enum" name="probe_kind" sce:underlying-type="uint8">
  <datamodel>
    <data id="variants">
      <sce:variant name="none" value="0"/>
      <sce:variant name="low" value="1"/>
      <sce:variant name="high" value="2"/>
    </data>
  </datamodel>
</scxml>
"#;

/// A record of a value of [`KIND`], one that may be absent, and a `uint32`
/// that may be absent.
const MARKED: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="probe_marked" sce:event-name="probe.marked">
  <sce:import kind="enum" src="probe_kind.scxml" as="Kind"/>
  <datamodel>
    <data id="kind" sce:type="enum:Kind" sce:direction="in"/>
    <data id="level" sce:type="optional&lt;enum:Kind&gt;" sce:direction="in"/>
    <data id="due" sce:type="optional&lt;uint32&gt;" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// An algorithm that takes a text of any length.
const GREET: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_greet" version="1.0">
  <sce:signature>
    <sce:param name="s" type="string[8]"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="s === 'ok'"/>
  </sce:body>
</scxml>
"#;

/// The pairs whose `hi` is above the one at `at`, at most three (`kept`, a
/// working list), then those of them whose `lo` is at least the first one's,
/// at most four (`picked`, the output); fails `precondition` where the first
/// one picked has a `hi` of 7. A parameter's element is read at an index no
/// guard holds inside (`pairs[at].hi`), a working list's and the output's
/// under a length guard (`kept[0].lo`, `picked[0].hi`).
const PICK: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_pick" version="1.0">
  <sce:import kind="event-schema" src="probe_pair.scxml" as="Pair"/>
  <sce:signature>
    <sce:param name="pairs" type="list&lt;record:Pair&gt;[8]"/>
    <sce:param name="at" type="uint32"/>
    <sce:return type="list&lt;record:Pair&gt;[4]" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="kept" type="list&lt;record:Pair&gt;[3]"/>
    <sce:foreach item="p" in="pairs">
      <sce:if cond="p.hi &gt; pairs[at].hi &amp;&amp; len(kept) &lt; 3">
        <sce:append target="kept" expr="p"/>
      </sce:if>
    </sce:foreach>
    <sce:var name="least" type="uint32" init="0"/>
    <sce:if cond="len(kept) &gt; 0">
      <sce:assign target="least" expr="kept[0].lo"/>
    </sce:if>
    <sce:var name="picked" type="list&lt;record:Pair&gt;[4]"/>
    <sce:foreach item="k" in="kept">
      <sce:if cond="k.lo &gt;= least &amp;&amp; len(picked) &lt; 4">
        <sce:append target="picked" expr="k"/>
      </sce:if>
    </sce:foreach>
    <sce:var name="first" type="uint64" init="0"/>
    <sce:if cond="len(picked) &gt; 0">
      <sce:assign target="first" expr="picked[0].hi"/>
    </sce:if>
    <sce:require cond="first !== 7"/>
    <sce:return expr="picked"/>
  </sce:body>
</scxml>
"#;

/// An algorithm named `name` over a list of [`PAIR`] records that declares no
/// failure, returning a `uint64`, whose body is `body`.
fn over_pairs(name: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="{name}" version="1.0">
  <sce:import kind="event-schema" src="probe_pair.scxml" as="Pair"/>
  <sce:signature>
    <sce:param name="pairs" type="list&lt;record:Pair&gt;[8]"/>
    <sce:return type="uint64"/>
  </sce:signature>
  <sce:body>
    {body}
  </sce:body>
</scxml>
"#
    )
}

/// The first pair's `hi` under a guard that holds the read inside.
const GUARDED: &str = r#"<sce:var name="first" type="uint64" init="0"/>
    <sce:if cond="len(pairs) &gt; 0">
      <sce:assign target="first" expr="pairs[0].hi"/>
    </sce:if>
    <sce:return expr="first"/>"#;

/// The first pair's `hi`, read where no guard holds it inside.
const UNGUARDED: &str = r#"<sce:return expr="pairs[0].hi"/>"#;

/// An algorithm over a list of [`NAMED`] records, `pairs`, that declares no
/// failure: a record whose text is the first pair's where that text is not
/// `a`, and whose `hi` is that text's length. The text is compared, counted
/// and copied into the record's text field, each under the guard that proves
/// `pairs[0]` inside.
const TEXT_READS: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_text" version="1.0">
  <sce:import kind="event-schema" src="probe_named.scxml" as="Named"/>
  <sce:signature>
    <sce:param name="pairs" type="list&lt;record:Named&gt;[8]"/>
    <sce:return type="record:Named"/>
  </sce:signature>
  <sce:body>
    <sce:var name="out" type="record:Named">
      <sce:set name="hi" expr="0"/>
      <sce:set name="name" expr="'none'"/>
    </sce:var>
    <sce:if cond="len(pairs) &gt; 0 &amp;&amp; pairs[0].name !== 'a'">
      <sce:assign target="out.hi" expr="len(pairs[0].name)"/>
      <sce:assign target="out.name" expr="pairs[0].name"/>
    </sce:if>
    <sce:return expr="out"/>
  </sce:body>
</scxml>
"#;

/// An algorithm over a list of [`NAMED`] records that lends the first one's
/// text to [`GREET`]'s `string` parameter, in an expression and with
/// `<sce:call>`.
const TEXT_LENT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_lent" version="1.0">
  <sce:import kind="event-schema" src="probe_named.scxml" as="Named"/>
  <sce:import kind="algorithm" src="probe_greet.scxml" as="Greet"/>
  <sce:signature>
    <sce:param name="pairs" type="list&lt;record:Named&gt;[8]"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:var name="greeted" type="bool" init="false"/>
    <sce:if cond="len(pairs) &gt; 0">
      <sce:assign target="greeted" expr="Greet(pairs[0].name)"/>
      <sce:call target="Greet" args="pairs[0].name"/>
    </sce:if>
    <sce:return expr="greeted"/>
  </sce:body>
</scxml>
"#;

/// An algorithm named `name` over a list of [`MARKED`] records, `marks`, that
/// declares no failure and returns a `uint64`, whose body is `body`.
fn over_marks(name: &str, body: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="{name}" version="1.0">
  <sce:import kind="event-schema" src="probe_marked.scxml" as="Marked"/>
  <sce:import kind="enum" src="probe_kind.scxml" as="Kind"/>
  <sce:signature>
    <sce:param name="marks" type="list&lt;record:Marked&gt;[8]"/>
    <sce:return type="uint64"/>
  </sce:signature>
  <sce:body>
    {body}
  </sce:body>
</scxml>
"#
    )
}

/// The first mark's value of an enum compared with a value of its enum, its
/// value of an enum that may be absent with another, its `uint32` that may be
/// absent read with a default, and the second mark's tested for absence.
const MARK_READS: &str = r#"<sce:var name="first" type="uint64" init="0"/>
    <sce:if cond="len(marks) &gt; 0 &amp;&amp; marks[0].kind === Kind.high &amp;&amp; marks[0].level !== Kind.low">
      <sce:assign target="first" expr="marks[0].due ?? 7"/>
    </sce:if>
    <sce:if cond="len(marks) &gt; 1 &amp;&amp; marks[1].due === null">
      <sce:assign target="first" expr="1"/>
    </sce:if>
    <sce:return expr="first"/>"#;

/// The present value of the first mark's `uint32` that may be absent, read
/// under a test of it, which proves nothing of an element read at an index.
const MARK_VALUE: &str = r#"<sce:var name="first" type="uint64" init="0"/>
    <sce:if cond="len(marks) &gt; 0 &amp;&amp; marks[0].due !== null">
      <sce:assign target="first" expr="marks[0].due.value"/>
    </sce:if>
    <sce:return expr="first"/>"#;

/// A field the element's schema does not declare.
const UNDECLARED: &str = r#"<sce:var name="first" type="uint64" init="0"/>
    <sce:if cond="len(pairs) &gt; 0 &amp;&amp; pairs[0].nope === 1">
      <sce:assign target="first" expr="1"/>
    </sce:if>
    <sce:return expr="first"/>"#;

/// The pair at `at` copied whole into a record local of its record, its `lo`
/// written, and the local returned, in a body that declares `may-fail`: the
/// one place the element of a list of records stands whole.
const COPY: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_copy" version="1.0">
  <sce:import kind="event-schema" src="probe_pair.scxml" as="Pair"/>
  <sce:signature>
    <sce:param name="pairs" type="list&lt;record:Pair&gt;[8]"/>
    <sce:param name="at" type="uint32"/>
    <sce:return type="record:Pair" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="picked" type="record:Pair" init="pairs[at]"/>
    <sce:assign target="picked.lo" expr="7"/>
    <sce:return expr="picked"/>
  </sce:body>
</scxml>
"#;

/// The first pair copied whole into a record local under a guard that holds
/// the index inside, in a body that declares no failure.
const COPY_UNFAILING: &str = r#"<sce:var name="total" type="uint64" init="0"/>
    <sce:if cond="len(pairs) &gt; 0">
      <sce:var name="first" type="record:Pair" init="pairs[0]"/>
      <sce:assign target="total" expr="first.hi"/>
    </sce:if>
    <sce:return expr="total"/>"#;

/// The first [`NAMED`] record copied into a record local of [`PAIR`], another
/// schema's, in a body that declares `may-fail`.
const COPY_OTHER: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       sce:kind="algorithm" name="probe_copy_other" version="1.0">
  <sce:import kind="event-schema" src="probe_pair.scxml" as="Pair"/>
  <sce:import kind="event-schema" src="probe_named.scxml" as="Named"/>
  <sce:signature>
    <sce:param name="names" type="list&lt;record:Named&gt;[8]"/>
    <sce:return type="uint64" may-fail="true"/>
  </sce:signature>
  <sce:body>
    <sce:var name="picked" type="record:Pair" init="names[0]"/>
    <sce:return expr="picked.hi"/>
  </sce:body>
</scxml>
"#;

/// A directory that holds the schemas and each of `documents`, by its name.
fn written(documents: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a scratch directory");
    std::fs::write(dir.path().join("probe_pair.scxml"), PAIR).expect("write the schema");
    std::fs::write(dir.path().join("probe_named.scxml"), NAMED).expect("write the schema");
    std::fs::write(dir.path().join("probe_kind.scxml"), KIND).expect("write the enum");
    std::fs::write(dir.path().join("probe_marked.scxml"), MARKED).expect("write the schema");
    std::fs::write(dir.path().join("probe_greet.scxml"), GREET).expect("write the callee");
    for (name, document) in documents {
        std::fs::write(dir.path().join(format!("{name}.scxml")), document)
            .expect("write the algorithm");
    }
    dir
}

/// What `language` generates for the document at `path`. Go is handed the
/// module path its imports are under, which every other backend ignores.
fn generated(path: &Path, language: Language) -> Result<GeneratedOutput, Located<ForgeError>> {
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/probe".to_string()),
        ..ForgeCompileOptions::default()
    };
    compile_forge_file(path, language, &[], &options)
}

/// Every file `language` generates for the document at `path`, as one text
/// with no whitespace.
fn compact(path: &Path, language: Language) -> String {
    generated(path, language)
        .unwrap_or_else(|e| {
            panic!(
                "{}: an algorithm that reads a field at an index is generated: {}",
                language.canonical_name(),
                e.error
            )
        })
        .files
        .iter()
        .flat_map(|(_, text)| text.chars())
        .filter(|c| !c.is_whitespace())
        .collect()
}

/// What `language` writes for each read of [`PICK`]: the parameter's checked
/// read, the working list's and the output's plain one, which the analysis
/// proves. Rust reads all three through the checked read, as it reads every
/// index of a body that declares `may-fail`.
fn expected(language: Language) -> &'static [&'static str] {
    match language {
        Language::Rust => &[
            "sce_forge_runtime::algorithm::checked::at_ref(&pairs,atasi128)?.hi",
            "sce_forge_runtime::algorithm::checked::at_ref(&kept,0)?.lo",
            "sce_forge_runtime::algorithm::checked::at_ref(&picked,0)?.hi",
        ],
        Language::C11 => &[
            "sce_forge_checked_index_from_u(&sce_failure_,at,pairs.len)",
            "pairs.data[at].hi",
            "sce_work_->kept.items[0].lo",
            ".items[0].hi",
        ],
        Language::Cpp => &[
            "SCE::Forge::Checked::at(sce_failure_,pairs,at).hi",
            "kept[0].lo",
            "picked[0].hi",
        ],
        Language::Go => &[
            "scealgorithm.AtU(&sceFailure,pairs[:],uint64(at)).Hi",
            "kept[0].Lo",
            "picked[0].Hi",
        ],
        Language::Kotlin => &[
            "com.sce.forge.runtime.SceChecked.at(pairs,at.toLong()).hi",
            "kept[0].lo",
            "picked[0].hi",
        ],
        Language::Python => &[
            "sce_algorithm.at(pairs,at).hi",
            "kept[0].lo",
            "picked[0].hi",
        ],
        Language::Swift => &["(tryChecked.at(pairs,at)).hi", "kept[0].lo", "picked[0].hi"],
    }
}

/// Every backend that generates algorithms reads a field of an element of a
/// parameter's, a working list's and the output's list of records at an
/// index, each as it reads any element of that list.
#[test]
fn every_backend_reads_a_field_of_an_element_at_an_index() {
    let dir = written(&[("probe_pick", PICK)]);
    let path = dir.path().join("probe_pick.scxml");
    let languages: Vec<Language> = emitting_in_part(ForgeKind::Algorithm).collect();
    assert!(
        languages.contains(&Language::Swift),
        "Swift generates algorithms in part: {languages:?}"
    );
    let mut missing = Vec::new();
    for language in languages {
        let code = compact(&path, language);
        for text in expected(language) {
            if !code.contains(text) {
                missing.push(format!(
                    "{}: `{text}` in:\n{code}",
                    language.canonical_name()
                ));
            }
        }
    }
    assert!(
        missing.is_empty(),
        "what each backend writes for a field read at an index is not found:\n{}",
        missing.join("\n")
    );
}

/// Rust reads every index of a body that declares `may-fail` through the
/// checked read, the reads the analysis proves among them (`kept[0]` under
/// `len(kept) > 0`, `picked[0]` under `len(picked) > 0`): a broken proof
/// there is the caller's `out-of-range`, not a stop
/// (`discharge_proven_reads` in `sce-build/src/forge/expr.rs`). A body that
/// declares no failure reads a proven index through the proved read
/// (`a_guarded_read_is_proven_in_a_body_that_declares_no_failure`).
#[test]
fn rust_reads_every_index_of_a_body_that_may_fail_through_the_checked_read() {
    let dir = written(&[("probe_pick", PICK)]);
    let code = compact(&dir.path().join("probe_pick.scxml"), Language::Rust);
    assert!(
        !code.contains("algorithm::proven::at"),
        "no read of a body that may fail is the proved one:\n{code}"
    );
    for read in [
        "algorithm::checked::at_ref(&pairs,atasi128)?",
        "algorithm::checked::at_ref(&kept,0)?",
        "algorithm::checked::at_ref(&picked,0)?",
    ] {
        assert!(
            code.contains(read),
            "`{read}` is not the checked read:\n{code}"
        );
    }
}

/// A body that declares no failure reads a field at an index a length guard
/// holds inside on every backend, and Rust prints it through the proved read.
#[test]
fn a_guarded_read_is_proven_in_a_body_that_declares_no_failure() {
    let dir = written(&[("probe_guarded", &over_pairs("probe_guarded", GUARDED))]);
    let path = dir.path().join("probe_guarded.scxml");
    for language in emitting_in_part(ForgeKind::Algorithm) {
        let code = compact(&path, language);
        if language == Language::Rust {
            assert!(
                code.contains("sce_forge_runtime::algorithm::proven::at_ref(&pairs,0).hi"),
                "the read is the proved read:\n{code}"
            );
            assert!(
                !code.contains("AlgorithmError"),
                "the algorithm declares no failure:\n{code}"
            );
        }
    }
}

/// A read no guard holds inside, in a body that declares no failure, is refused
/// on every backend as an index read that can miss: the field read at an index
/// is judged as any index read is.
#[test]
fn an_unguarded_read_is_refused_in_a_body_that_declares_no_failure() {
    let dir = written(&[("probe_unguarded", &over_pairs("probe_unguarded", UNGUARDED))]);
    let path = dir.path().join("probe_unguarded.scxml");
    for language in emitting_in_part(ForgeKind::Algorithm) {
        let lane = language.canonical_name();
        let refusal = match generated(&path, language) {
            Ok(_) => panic!("{lane} generated a read of `pairs[0]` that can miss"),
            Err(refusal) => refusal,
        };
        let record = refusal.error.to_diagnostics().remove(0);
        assert!(
            matches!(
                record.code,
                DiagnosticCode::AlgorithmUndeclaredIntegerFailure
            ),
            "{lane}: {}",
            refusal.error
        );
    }
}

/// How `language` reads the field `field` of the element at `index` of the
/// list parameter `list` where a guard proves the index inside: Rust through
/// the proved read, C11 through the view's `data`, Go by the exported name of
/// the field, every other backend as it indexes the list.
fn element_read(language: Language, list: &str, index: u32, field: &str) -> String {
    match language {
        Language::Rust => {
            format!("sce_forge_runtime::algorithm::proven::at_ref(&{list},{index}).{field}")
        }
        Language::C11 => format!("{list}.data[{index}].{field}"),
        Language::Go => {
            let mut exported = field.chars();
            let first = exported.next().map(|c| c.to_ascii_uppercase());
            format!(
                "{list}[{index}].{}{}",
                first.map(String::from).unwrap_or_default(),
                exported.as_str()
            )
        }
        Language::Cpp | Language::Kotlin | Language::Python | Language::Swift => {
            format!("{list}[{index}].{field}")
        }
    }
}

/// Each of `texts` missing from what `language` generates for the document at
/// `path`, with the code, for the report.
fn missing_in(path: &Path, language: Language, texts: &[String]) -> Vec<String> {
    let code = compact(path, language);
    texts
        .iter()
        .filter(|text| !code.contains(text.as_str()))
        .map(|text| format!("{}: `{text}` in:\n{code}", language.canonical_name()))
        .collect()
}

/// Every backend that generates algorithms compares, counts and copies a text
/// field read at an index as it does a record's text: the element read as any
/// element of the list is, the text through it in the backend's read-only
/// text (Rust `.as_str()`, C11 the buffer's `data`), and the copy widened from
/// the bounded text itself (Rust a borrow of it). Turns red where
/// `AlgorithmTypes::collect` (`sce-build/crates/emit/src/forge/generator.rs`) registers no
/// text field of the element, where `record_text_place`
/// (`sce-build/src/forge/expr.rs`) reads no element's text, or where
/// `judge_text_write` takes no element's text for a source.
#[test]
fn every_backend_reads_a_text_field_at_an_index_as_a_records_text() {
    let dir = written(&[("probe_text", TEXT_READS)]);
    let path = dir.path().join("probe_text.scxml");
    let mut missing = Vec::new();
    for language in emitting_in_part(ForgeKind::Algorithm) {
        let read = element_read(language, "pairs", 0, "name");
        let texts = match language {
            Language::Rust => vec![format!("{read}.as_str()"), format!("::widened(&{read})")],
            Language::C11 => vec![format!("{read}.data")],
            Language::Cpp
            | Language::Go
            | Language::Kotlin
            | Language::Python
            | Language::Swift => {
                vec![read]
            }
        };
        missing.extend(missing_in(&path, language, &texts));
    }
    assert!(
        missing.is_empty(),
        "a text read at an index is not read as a record's text:\n{}",
        missing.join("\n")
    );
}

/// Every backend that generates algorithms in whole lends a text field read at
/// an index to a `string` parameter, in an expression and with `<sce:call>`,
/// and Rust lends it as the `&str` it compares. Turns red where
/// `reject_record_text_misuse` admits no element's text as a lent argument, or
/// where `transpile_argument` (`sce-build/src/forge/expr.rs`) lowers it by a
/// rename an element's text has none of.
#[test]
fn a_text_field_read_at_an_index_is_lent_to_a_string_parameter() {
    let dir = written(&[("probe_lent", TEXT_LENT)]);
    let path = dir.path().join("probe_lent.scxml");
    let mut refused = Vec::new();
    for language in emitting(ForgeKind::Algorithm) {
        match generated(&path, language) {
            Ok(output) if language == Language::Rust => {
                let code: String = output
                    .files
                    .iter()
                    .flat_map(|(_, text)| text.chars())
                    .filter(|c| !c.is_whitespace())
                    .collect();
                let lent = format!("{}.as_str()", element_read(language, "pairs", 0, "name"));
                assert!(
                    code.contains(&lent),
                    "the Rust does not lend the text as `{lent}`:\n{code}"
                );
            }
            Ok(_) => {}
            Err(refusal) => refused.push(format!("{language:?}: {}", refusal.error)),
        }
    }
    assert!(refused.is_empty(), "{}", refused.join("\n"));
}

/// Every backend that generates algorithms reads a value of an enum, a value of
/// an enum that may be absent and a number that may be absent at an index as
/// it reads those fields of a record: compared, tested for absence and read
/// with a default. Turns red where `AlgorithmTypes::collect` registers only
/// the fields of a number or a `bool` of the element.
#[test]
fn every_backend_reads_an_enum_and_a_field_that_may_be_absent_at_an_index() {
    let dir = written(&[("probe_marks", &over_marks("probe_marks", MARK_READS))]);
    let path = dir.path().join("probe_marks.scxml");
    let mut missing = Vec::new();
    for language in emitting_in_part(ForgeKind::Algorithm) {
        let texts = vec![
            element_read(language, "marks", 0, "kind"),
            element_read(language, "marks", 0, "level"),
            element_read(language, "marks", 0, "due"),
            element_read(language, "marks", 1, "due"),
        ];
        missing.extend(missing_in(&path, language, &texts));
    }
    assert!(
        missing.is_empty(),
        "a field of an enum or one that may be absent is not read at an index:\n{}",
        missing.join("\n")
    );
}

/// The code and the text of the refusal of the document at `path` on
/// `language`, which must refuse it.
fn refusal_of(path: &Path, language: Language) -> (DiagnosticCode, String) {
    let lane = language.canonical_name();
    let refusal = match generated(path, language) {
        Ok(_) => panic!("{lane} generated a read the build refuses"),
        Err(refusal) => refusal,
    };
    let record = refusal.error.to_diagnostics().remove(0);
    (record.code, refusal.error.to_string())
}

/// The present value of a field that may be absent is read at an index
/// nowhere: a test of `xs[i].due` proves nothing of the element the next read
/// at that index reads, so the read is refused as one no test proves, on every
/// backend. Turns red where `narrowing::subject` names an element read at an
/// index.
#[test]
fn the_value_of_a_field_that_may_be_absent_is_refused_at_an_index() {
    let dir = written(&[("probe_value", &over_marks("probe_value", MARK_VALUE))]);
    let path: PathBuf = dir.path().join("probe_value.scxml");
    for language in emitting_in_part(ForgeKind::Algorithm) {
        let (code, why) = refusal_of(&path, language);
        assert!(
            matches!(code, DiagnosticCode::ExpressionOptionalReadUnproven),
            "{}: {code:?}: {why}",
            language.canonical_name()
        );
    }
}

/// A field the element's schema does not declare is refused at the field,
/// naming the read, on every backend.
#[test]
fn a_field_the_schema_does_not_declare_is_refused_at_an_index() {
    let dir = written(&[(
        "probe_undeclared",
        &over_pairs("probe_undeclared", UNDECLARED),
    )]);
    let path: PathBuf = dir.path().join("probe_undeclared.scxml");
    for language in emitting_in_part(ForgeKind::Algorithm) {
        let (code, why) = refusal_of(&path, language);
        assert!(
            matches!(code, DiagnosticCode::ExpressionUnsupportedConstruct)
                && why.contains("`pairs[…].nope`")
                && why.contains("a field the element's schema does not declare"),
            "{}: {why}",
            language.canonical_name()
        );
    }
}

/// What `language` writes for the element [`COPY`] copies whole: the
/// parameter's checked read, Rust's element cloned out of the reference its
/// read lends, C11's struct beside the zero of its type, Python's copy of the
/// payload object.
fn copied(language: Language) -> &'static [&'static str] {
    match language {
        Language::Rust => {
            &["sce_forge_runtime::algorithm::checked::at_ref(&pairs,atasi128)?.clone()"]
        }
        Language::C11 => &[
            "sce_forge_checked_index_from_u(&sce_failure_,at,pairs.len)",
            "(__typeof__(pairs.data[at])){0}",
        ],
        Language::Cpp => &["SCE::Forge::Checked::at(sce_failure_,pairs,at)"],
        Language::Go => &["scealgorithm.AtU(&sceFailure,pairs[:],uint64(at))"],
        Language::Kotlin => &["com.sce.forge.runtime.SceChecked.at(pairs,at.toLong())"],
        Language::Python => &["sce_algorithm.copied(sce_algorithm.at(pairs,at))"],
        Language::Swift => &["(tryChecked.at(pairs,at))"],
    }
}

/// Every backend that generates algorithms copies the element of a list of
/// records read whole at an index into a record local of its record, by the
/// checked read of the index, as it copies a record it holds. Turns red where
/// the `RecordFromCall` arm of `lower_algorithm_stmt`
/// (`sce-build/crates/emit/src/forge/generator.rs`) lowers the element as a call, where
/// `reject_unnamed_record_elements` refuses it at `Position::ElementCopied`,
/// where Rust's checked read copies the element out (`at`) instead of
/// cloning it, where C11's filler is `0`, or where Python hands the list's
/// own object.
#[test]
fn every_backend_copies_an_element_whole_into_a_record_local() {
    let dir = written(&[("probe_copy", COPY)]);
    let path = dir.path().join("probe_copy.scxml");
    let mut missing = Vec::new();
    for language in emitting_in_part(ForgeKind::Algorithm) {
        let texts: Vec<String> = copied(language).iter().map(|t| t.to_string()).collect();
        missing.extend(missing_in(&path, language, &texts));
    }
    assert!(
        missing.is_empty(),
        "an element copied whole is not read as each backend copies a record:\n{}",
        missing.join("\n")
    );
}

/// An element copied whole in a body that declares no failure is refused on
/// every backend, though a guard holds its index inside: the copy is read by
/// the checked read, whose failure only a `may-fail` body hands on. Turns red
/// where `judge_record_element_copy` (`sce-build/src/forge/expr.rs`) admits
/// a body that does not receive failures.
#[test]
fn an_element_is_copied_whole_only_in_a_body_that_may_fail() {
    let dir = written(&[(
        "probe_copy_unfailing",
        &over_pairs("probe_copy_unfailing", COPY_UNFAILING),
    )]);
    let path: PathBuf = dir.path().join("probe_copy_unfailing.scxml");
    for language in emitting_in_part(ForgeKind::Algorithm) {
        let (code, why) = refusal_of(&path, language);
        assert!(
            matches!(code, DiagnosticCode::ExpressionUnsupportedConstruct)
                && why.contains("`pairs[0]`, an element copied into a record local of record:Pair")
                && why.contains("does not declare `may-fail`"),
            "{}: {why}",
            language.canonical_name()
        );
    }
}

/// An element of a list of another schema's records copied into a record
/// local is refused on every backend, naming both records. Turns red where
/// the judge of the copy compares no schema, or compares the aliases' spelling
/// in place of the schema's identity it is handed.
#[test]
fn an_element_of_another_record_is_not_copied_into_a_record_local() {
    let dir = written(&[("probe_copy_other", COPY_OTHER)]);
    let path: PathBuf = dir.path().join("probe_copy_other.scxml");
    for language in emitting_in_part(ForgeKind::Algorithm) {
        let (code, why) = refusal_of(&path, language);
        assert!(
            matches!(code, DiagnosticCode::ExpressionUnsupportedConstruct)
                && why.contains("an element of a list of record:Named, copied into a record local of record:Pair"),
            "{}: {why}",
            language.canonical_name()
        );
    }
}
